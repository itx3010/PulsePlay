#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod catalog;
mod models;
mod server;
mod spotify;
mod store;
mod tray;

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
    let port = resolve_port();
    let root_dir = find_root_dir();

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
                let _ = audio_warm.check_yt_dlp().await;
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

    // Desktop mode: single-instance mutex (second launch restores existing tray window)
    let single_guard = match tray::acquire_single_instance() {
        Some(g) => g,
        None => return,
    };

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
                let _ = audio_warm.check_yt_dlp().await;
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
            // Bound graceful drain to 2s so open audio streams/keep-alive sockets never hang exit.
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
