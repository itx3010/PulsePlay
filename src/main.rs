#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod audio_cache;
mod backup;
mod bundled_deps;
mod catalog;
mod discord_rpc;
mod downloads;
mod lan_sync;
mod library_ops;
mod lyrics;
mod models;
mod native_audio;
mod server;
mod sponsorblock;
mod spotify;
mod stats;
mod store;
mod tray;
mod ui;
mod updater;
mod webview_host;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

fn find_root_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent().map(|p| p.to_path_buf());
        for _ in 0..4 {
            if let Some(d) = dir.clone() {
                if d.join("web").join("index.html").is_file()
                    || d.join("Cargo.toml").is_file()
                    || d.join("data").join("settings.json").is_file()
                {
                    return d;
                }
                dir = d.parent().map(|p| p.to_path_buf());
            } else {
                break;
            }
        }
        if let Some(p) = exe.parent() {
            return p.to_path_buf();
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn resolve_port() -> u16 {
    std::env::var("PULSEPLAY_PORT")
        .ok()
        .and_then(|s| s.trim().parse::<u16>().ok())
        .filter(|&p| p > 0)
        .unwrap_or(43821)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let server_only = args.iter().any(|a| a == "--server-only");
    let web_mode = args.iter().any(|a| a == "--web");
    let gpui_mode = args.iter().any(|a| a == "--gpui");
    let port = resolve_port();
    let root_dir = find_root_dir();

    updater::wait_for_previous_instance(&args);
    updater::cleanup_old_binaries(&root_dir);

    if server_only {
        let rt = match tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => {
                eprintln!("Failed to start runtime: {e}");
                std::process::exit(1);
            }
        };
        rt.block_on(async move {
            let state = match server::AppState::new(&root_dir, port) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("Init error: {e}");
                    std::process::exit(1);
                }
            };
            let audio_warm = Arc::clone(&state.audio);
            tokio::spawn(async move {
                tokio::join!(audio_warm.warm_innertube_session(), audio_warm.check_yt_dlp());
            });

            let router = server::build_router(state);
            let addr = SocketAddr::from(([127, 0, 0, 1], port));
            let listener = match tokio::net::TcpListener::bind(addr).await {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("Failed to bind {addr}: {e}");
                    std::process::exit(1);
                }
            };
            println!("PulsePlay Rust server listening on http://{addr}");
            let shutdown = async {
                let _ = tokio::signal::ctrl_c().await;
            };
            if let Err(e) = axum::serve(listener, router)
                .with_graceful_shutdown(shutdown)
                .await
            {
                eprintln!("Server error: {e}");
                std::process::exit(1);
            }
        });
        return;
    }

    let single_guard = match tray::acquire_single_instance() {
        Some(g) => g,
        None => return,
    };

    if web_mode {
        run_web_desktop(root_dir, port, single_guard);
        return;
    }

    if gpui_mode {
        run_gpui_desktop(root_dir, port, single_guard);
        return;
    }

    run_webview_desktop(root_dir, port, single_guard);
}

fn spawn_update_watcher(rt: &tokio::runtime::Runtime, updater: Arc<updater::UpdateManager>) {
    rt.spawn(async move {
        tokio::time::sleep(Duration::from_secs(4)).await;
        loop {
            let _ = updater.check_for_updates(false).await;
            if let Some((title, body)) = updater.take_unnotified_update().await {
                tray::show_update_notification(&title, &body);
            }
            tokio::time::sleep(updater::PERIODIC_UPDATE_CHECK_INTERVAL).await;
        }
    });
}

fn run_webview_desktop(root_dir: PathBuf, port: u16, single_guard: tray::SingleInstanceGuard) {
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => Arc::new(rt),
        Err(e) => {
            drop(single_guard);
            tray::show_error_box(&format!("Pulse Play failed to start runtime:\n{e}"));
            std::process::exit(1);
        }
    };

    let state = match server::AppState::new(&root_dir, port) {
        Ok(s) => s,
        Err(e) => {
            drop(single_guard);
            tray::show_error_box(&format!("Pulse Play failed to start:\n{e}"));
            std::process::exit(1);
        }
    };

    let audio_warm = Arc::clone(&state.audio);
    rt.spawn(async move {
        tokio::join!(audio_warm.warm_innertube_session(), audio_warm.check_yt_dlp());
    });
    spawn_update_watcher(&rt, Arc::clone(&state.updater));

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = match rt.block_on(tokio::net::TcpListener::bind(addr)) {
        Ok(l) => l,
        Err(e) => {
            drop(single_guard);
            tray::show_error_box(&format!("Could not bind http://127.0.0.1:{port}:\n{e}"));
            std::process::exit(1);
        }
    };

    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
    let state_server = Arc::clone(&state);
    let server_handle = rt.spawn(async move {
        let router = server::build_router(state_server);
        let _ = axum::serve(listener, router)
            .with_graceful_shutdown(async {
                let _ = stop_rx.await;
            })
            .await;
    });

    let webview_ready = bundled_deps::ensure_webview2_runtime(&root_dir).is_ok();
    let fallback_to_gpui = if webview_ready {
        let (media_tx, media_rx) = mpsc::channel();
        let mut tray_handle = tray::start_gpui_tray(Arc::clone(&state.minimize_to_tray), media_tx);
        let run_result = webview_host::run_webview_desktop(&root_dir, port, media_rx);
        tray_handle.shutdown();
        run_result.is_err()
    } else {
        true
    };

    if fallback_to_gpui {
        let (media_tx, media_rx) = mpsc::channel();
        let mut tray_handle = tray::start_gpui_tray(Arc::clone(&state.minimize_to_tray), media_tx);
        ui::launch_gpui_desktop(Arc::clone(&state), Arc::clone(&rt), media_rx);
        tray_handle.shutdown();
    }

    let _ = stop_tx.send(());
    rt.block_on(async move {
        let _ = tokio::time::timeout(Duration::from_secs(2), server_handle).await;
    });
    if let Ok(owned_rt) = Arc::try_unwrap(rt) {
        owned_rt.shutdown_timeout(Duration::from_secs(2));
    }
    drop(single_guard);
}

fn run_gpui_desktop(root_dir: PathBuf, port: u16, single_guard: tray::SingleInstanceGuard) {
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => Arc::new(rt),
        Err(e) => {
            drop(single_guard);
            tray::show_error_box(&format!("Pulse Play failed to start runtime:\n{e}"));
            std::process::exit(1);
        }
    };

    let state = match server::AppState::new(&root_dir, port) {
        Ok(s) => s,
        Err(e) => {
            drop(single_guard);
            tray::show_error_box(&format!("Pulse Play failed to start:\n{e}"));
            std::process::exit(1);
        }
    };

    let audio_warm = Arc::clone(&state.audio);
    rt.spawn(async move {
        tokio::join!(audio_warm.warm_innertube_session(), audio_warm.check_yt_dlp());
    });
    spawn_update_watcher(&rt, Arc::clone(&state.updater));

    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
    let state_server = Arc::clone(&state);
    let server_handle = rt.spawn(async move {
        let router = server::build_router(state_server);
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        if let Ok(listener) = tokio::net::TcpListener::bind(addr).await {
            let _ = axum::serve(listener, router)
                .with_graceful_shutdown(async {
                    let _ = stop_rx.await;
                })
                .await;
        }
    });

    let (media_tx, media_rx) = mpsc::channel();
    let mut tray_handle = tray::start_gpui_tray(Arc::clone(&state.minimize_to_tray), media_tx);
    ui::launch_gpui_desktop(state, Arc::clone(&rt), media_rx);
    tray_handle.shutdown();

    let _ = stop_tx.send(());
    rt.block_on(async move {
        let _ = tokio::time::timeout(Duration::from_secs(2), server_handle).await;
    });
    if let Ok(owned_rt) = Arc::try_unwrap(rt) {
        owned_rt.shutdown_timeout(Duration::from_secs(2));
    }
    drop(single_guard);
}

fn run_web_desktop(root_dir: PathBuf, port: u16, single_guard: tray::SingleInstanceGuard) {
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();

    let root_for_server = root_dir.clone();
    let server_thread = thread::spawn(move || {
        let rt = match tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => {
                let _ = ready_tx.send(Err(format!("Tokio runtime error: {e}")));
                return;
            }
        };

        rt.block_on(async move {
            let state = match server::AppState::new(&root_for_server, port) {
                Ok(s) => s,
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            let audio_warm = Arc::clone(&state.audio);
            tokio::spawn(async move {
                tokio::join!(audio_warm.warm_innertube_session(), audio_warm.check_yt_dlp());
            });

            let router = server::build_router(state);
            let addr = SocketAddr::from(([127, 0, 0, 1], port));
            let listener = match tokio::net::TcpListener::bind(addr).await {
                Ok(l) => l,
                Err(e) => {
                    let _ = ready_tx.send(Err(format!(
                        "Could not bind http://127.0.0.1:{port}: {e}"
                    )));
                    return;
                }
            };
            let _ = ready_tx.send(Ok(()));

            let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
            let serve_handle = tokio::spawn(async move {
                let _ = axum::serve(listener, router)
                    .with_graceful_shutdown(async {
                        let _ = stop_rx.await;
                    })
                    .await;
            });

            let _ = shutdown_rx.await;
            let _ = stop_tx.send(());
            let _ = tokio::time::timeout(Duration::from_secs(2), serve_handle).await;
        });

        rt.shutdown_timeout(Duration::from_secs(2));
    });

    match ready_rx.recv() {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            drop(single_guard);
            tray::show_error_box(&format!("Pulse Play failed to start:\n{e}"));
            std::process::exit(1);
        }
        Err(_) => {
            drop(single_guard);
            tray::show_error_box("Pulse Play backend exited unexpectedly.");
            std::process::exit(1);
        }
    }

    let app_url = format!("http://127.0.0.1:{port}");
    let exit_code = tray::run_desktop_host(&root_dir, &app_url);

    let _ = shutdown_tx.send(());
    let _ = server_thread.join();
    drop(single_guard);
    if exit_code != 0 {
        std::process::exit(exit_code);
    }
}
