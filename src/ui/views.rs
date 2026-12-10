use crate::library_ops;
use crate::models::{
    AlbumSummary, Artist, MixCard, Playlist, SearchResponse, ShowcaseCard, StationCard, Track,
};
use crate::native_audio::PlaybackState;
use crate::tray;
use crate::ui::app::{HomeFilter, PulsePlayApp, SettingsTab, ViewRoute};
use crate::ui::theme::{all_themes, hex_color_or, ThemePalette};
use gpui::{
    div, img, prelude::*, px, rgba, Context, Div, FontWeight, Hsla, IntoElement, MouseButton,
    ObjectFit,
};

pub fn format_duration(ms: u64) -> String {
    let total_sec = ms / 1000;
    let mins = total_sec / 60;
    let secs = total_sec % 60;
    format!("{mins}:{secs:02}")
}

pub fn format_total_duration(tracks: &[Track]) -> String {
    let total_sec: u64 = tracks.iter().map(|t| t.duration_ms / 1000).sum();
    let hours = total_sec / 3600;
    let mins = (total_sec % 3600) / 60;
    if hours > 0 {
        format!("{hours} hr {mins} min")
    } else if mins > 0 {
        format!("{mins} min")
    } else {
        format!("{total_sec} sec")
    }
}

pub fn format_fans(fans: u64) -> String {
    if fans >= 1_000_000 {
        format!("{:.1}M fans", fans as f64 / 1_000_000.0)
    } else if fans >= 1_000 {
        format!("{:.1}K fans", fans as f64 / 1_000.0)
    } else if fans > 0 {
        format!("{fans} fans")
    } else {
        "Verified Artist".to_string()
    }
}

pub fn time_greeting() -> &'static str {
    let hour = tray::local_hour();
    if hour < 12 {
        "Good morning"
    } else if hour < 18 {
        "Good afternoon"
    } else {
        "Good evening"
    }
}

pub fn render_cover(
    app: &PulsePlayApp,
    url: &str,
    size_px: f32,
    radius_px: f32,
    monogram: &str,
    tint: Option<Hsla>,
) -> Div {
    let theme = app.theme;
    let bg = tint.unwrap_or(theme.bg_elevated);
    let mut frame = div()
        .w(px(size_px))
        .h(px(size_px))
        .flex_none()
        .rounded(px(radius_px))
        .overflow_hidden()
        .bg(bg)
        .border_1()
        .border_color(theme.stroke)
        .flex()
        .items_center()
        .justify_center();

    if let Some(render_img) = app.cover_image(url) {
        frame = frame.child(
            img(render_img)
                .w(px(size_px))
                .h(px(size_px))
                .object_fit(ObjectFit::Cover),
        );
    } else {
        let initial = monogram
            .trim()
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "♪".to_string());
        let font_sz = (size_px * 0.36).clamp(12.0, 44.0);
        frame = frame.child(
            div()
                .text_size(px(font_sz))
                .font_weight(FontWeight::BOLD)
                .text_color(theme.text_secondary)
                .child(initial),
        );
    }
    frame
}

fn section_header(title: &str, subtitle: Option<&str>, theme: ThemePalette) -> Div {
    let mut row = div()
        .flex()
        .items_end()
        .justify_between()
        .mb(px(12.0))
        .mt(px(22.0))
        .child(
            div()
                .text_size(px(19.0))
                .font_weight(FontWeight::BOLD)
                .text_color(theme.text_primary)
                .child(title.to_string()),
        );
    if let Some(sub) = subtitle {
        row = row.child(
            div()
                .text_size(px(12.0))
                .text_color(theme.text_muted)
                .child(sub.to_string()),
        );
    }
    row
}

fn empty_state_box(
    title: &str,
    description: &str,
    cta_label: Option<&str>,
    theme: ThemePalette,
    on_cta: Option<Box<dyn Fn(&mut PulsePlayApp, &mut Context<PulsePlayApp>)>>,
    cx: &mut Context<PulsePlayApp>,
) -> Div {
    let mut box_div = div()
        .w_full()
        .my(px(20.0))
        .p(px(28.0))
        .rounded(px(14.0))
        .bg(theme.bg_card)
        .border_1()
        .border_color(theme.stroke)
        .flex()
        .flex_col()
        .items_start()
        .gap(px(8.0))
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_primary)
                .child(title.to_string()),
        )
        .child(
            div()
                .text_size(px(13.0))
                .text_color(theme.text_secondary)
                .child(description.to_string()),
        );

    if let (Some(label), Some(handler)) = (cta_label, on_cta) {
        box_div = box_div.child(
            div()
                .mt(px(8.0))
                .px(px(16.0))
                .py(px(8.0))
                .rounded_full()
                .bg(theme.accent)
                .text_color(theme.accent_fg)
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .hover(move |s| s.bg(theme.accent_hover))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        handler(this, cx);
                    }),
                )
                .child(label.to_string()),
        );
    }
    box_div
}

fn loading_state_box(label: &str, theme: ThemePalette) -> Div {
    div()
        .w_full()
        .my(px(20.0))
        .p(px(28.0))
        .rounded(px(14.0))
        .bg(theme.bg_card)
        .border_1()
        .border_color(theme.stroke)
        .flex()
        .items_center()
        .gap(px(12.0))
        .child(
            div()
                .w(px(10.0))
                .h(px(10.0))
                .rounded_full()
                .bg(theme.accent),
        )
        .child(
            div()
                .text_size(px(14.0))
                .text_color(theme.text_secondary)
                .child(label.to_string()),
        )
}

pub fn render_main_view(app: &PulsePlayApp, cx: &mut Context<PulsePlayApp>) -> Div {
    match &app.route {
        ViewRoute::Home => render_home(app, cx),
        ViewRoute::Search => render_search(app, cx),
        ViewRoute::Liked => render_liked(app, cx),
        ViewRoute::History => render_history(app, cx),
        ViewRoute::Playlist(id) => render_playlist(app, id, cx),
        ViewRoute::Artist => render_artist(app, cx),
        ViewRoute::Album => render_album(app, cx),
        ViewRoute::Station => render_station(app, cx),
        ViewRoute::Settings => render_settings(app, cx),
    }
}

fn render_home(app: &PulsePlayApp, cx: &mut Context<PulsePlayApp>) -> Div {
    let theme = app.theme;
    let filters = [
        (HomeFilter::All, "All"),
        (HomeFilter::Arab, "Arab Trending"),
        (HomeFilter::Global, "Global"),
        (HomeFilter::Mixes, "Top Mixes"),
        (HomeFilter::Stations, "Radio Stations"),
        (HomeFilter::Artists, "Artists"),
    ];

    let mut chips = div().flex().flex_wrap().gap(px(8.0)).mb(px(16.0));
    for (filter, label) in filters {
        let active = app.home_filter == filter;
        let bg = if active {
            theme.accent
        } else {
            theme.bg_elevated
        };
        let fg = if active {
            theme.accent_fg
        } else {
            theme.text_secondary
        };
        let hover_bg = if active {
            theme.accent_hover
        } else {
            theme.bg_hover
        };
        chips = chips.child(
            div()
                .px(px(14.0))
                .py(px(6.0))
                .rounded_full()
                .bg(bg)
                .border_1()
                .border_color(if active { theme.accent } else { theme.stroke })
                .text_size(px(12.5))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(fg)
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.home_filter = filter;
                        cx.notify();
                    }),
                )
                .child(label),
        );
    }

    let mut root = div()
        .flex()
        .flex_col()
        .w_full()
        .p(px(22.0))
        .child(chips)
        .child(
            div()
                .text_size(px(28.0))
                .font_weight(FontWeight::BOLD)
                .text_color(theme.text_primary)
                .mb(px(16.0))
                .child(time_greeting()),
        );

    root = root.child(render_quick_grid(app, cx));

    if app.home_filter == HomeFilter::All && !app.history.recent_tracks.is_empty() {
        let recent_tracks: Vec<Track> = app
            .history
            .recent_tracks
            .iter()
            .take(6)
            .map(|r| r.to_track())
            .collect();
        root = root
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .mb(px(12.0))
                    .mt(px(22.0))
                    .child(
                        div()
                            .text_size(px(19.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_primary)
                            .child("Recently played"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.accent)
                            .cursor_pointer()
                            .hover(move |s| s.text_color(theme.accent_hover))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.route = ViewRoute::History;
                                    cx.notify();
                                }),
                            )
                            .child("See all"),
                    ),
            )
            .child(render_track_card_grid(app, &recent_tracks, 6, cx));
    }

    if app.home_loading && app.home_feed.is_none() {
        return root.child(loading_state_box("Loading live catalog and mixes...", theme));
    }

    if let Some(err) = &app.home_error {
        if app.home_feed.is_none() {
            return root.child(empty_state_box(
                "Could not load catalog",
                err,
                Some("Retry"),
                theme,
                Some(Box::new(|this, cx| this.load_home_feed(cx))),
                cx,
            ));
        }
    }

    let Some(feed) = &app.home_feed else {
        return root;
    };

    let show_all = app.home_filter == HomeFilter::All;

    if (show_all || app.home_filter == HomeFilter::Mixes) && !feed.top_mixes.is_empty() {
        root = root
            .child(section_header("Your top mixes", Some("Personalized"), theme))
            .child(render_mix_grid(app, &feed.top_mixes, cx));
    }

    if (show_all || app.home_filter == HomeFilter::Stations) && !feed.stations.is_empty() {
        root = root
            .child(section_header(
                "Recommended stations",
                Some("Non-stop artist radio"),
                theme,
            ))
            .child(render_station_grid(app, &feed.stations, cx));
    }

    if (show_all || app.home_filter == HomeFilter::Arab) && !feed.arab_trending.is_empty() {
        root = root
            .child(section_header("Arab Trending", Some("Live charts"), theme))
            .child(render_track_card_grid(app, &feed.arab_trending, 10, cx));
    }

    if (show_all || app.home_filter == HomeFilter::Artists) && !feed.favorite_artists.is_empty() {
        root = root
            .child(section_header("Your favorite artists", None, theme))
            .child(render_artist_grid(app, &feed.favorite_artists, 10, cx));
    }

    if show_all && !feed.recommended_today.is_empty() {
        root = root
            .child(section_header("Recommended for today", None, theme))
            .child(render_track_card_grid(app, &feed.recommended_today, 10, cx));
    }

    if matches!(
        app.home_filter,
        HomeFilter::All | HomeFilter::Mixes | HomeFilter::Arab | HomeFilter::Global
    ) && !feed.made_for_you.is_empty()
    {
        let items: Vec<&ShowcaseCard> = feed
            .made_for_you
            .iter()
            .filter(|m| showcase_matches_filter(app.home_filter, &m.region))
            .collect();
        if !items.is_empty() {
            root = root
                .child(section_header(
                    "Made for you",
                    Some("Curated mixes & radio"),
                    theme,
                ))
                .child(render_showcase_grid(app, &items, cx));
        }
    }

    if (show_all || app.home_filter == HomeFilter::Global) && !feed.global_tracks.is_empty() {
        root = root
            .child(section_header("Global Trending", Some("Top charts"), theme))
            .child(render_track_card_grid(app, &feed.global_tracks, 10, cx));
    }

    if (show_all || app.home_filter == HomeFilter::Global) && !feed.global_albums.is_empty() {
        root = root
            .child(section_header("Popular albums", None, theme))
            .child(render_album_grid(app, &feed.global_albums, 10, cx));
    }

    if show_all && !app.library.playlists.is_empty() {
        let pl_count = app.library.playlists.len();
        let sub = format!(
            "{pl_count} {}",
            if pl_count == 1 { "playlist" } else { "playlists" }
        );
        root = root
            .child(section_header("Your imported playlists", Some(&sub), theme))
            .child(render_playlist_card_grid(app, &app.library.playlists, cx));
    }

    root
}

fn render_quick_grid(app: &PulsePlayApp, cx: &mut Context<PulsePlayApp>) -> Div {
    let theme = app.theme;
    let mut grid = div().flex().flex_wrap().gap(px(10.0)).mb(px(8.0));

    let liked_count = app.library.liked_tracks.len();
    grid = grid.child(
        div()
            .w(px(230.0))
            .h(px(56.0))
            .rounded(px(10.0))
            .bg(theme.bg_card)
            .border_1()
            .border_color(theme.stroke)
            .overflow_hidden()
            .flex()
            .items_center()
            .gap(px(12.0))
            .pr(px(12.0))
            .cursor_pointer()
            .hover(move |s| s.bg(theme.bg_hover))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.route = ViewRoute::Liked;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .w(px(56.0))
                    .h(px(56.0))
                    .flex_none()
                    .bg(theme.accent)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(20.0))
                    .text_color(theme.accent_fg)
                    .child("♥"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text_primary)
                            .truncate()
                            .child("Liked Songs"),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(theme.text_muted)
                            .child(format!("{liked_count} songs")),
                    ),
            ),
    );

    for pl in app.library.playlists.iter().take(3) {
        let pl_id = pl.id.clone();
        let cover_url = if !pl.image.is_empty() {
            pl.image.clone()
        } else {
            pl.tracks
                .first()
                .map(|t| t.image.clone())
                .unwrap_or_default()
        };
        let name = pl.name.clone();
        let count = pl.tracks.len();
        grid = grid.child(
            div()
                .w(px(230.0))
                .h(px(56.0))
                .rounded(px(10.0))
                .bg(theme.bg_card)
                .border_1()
                .border_color(theme.stroke)
                .overflow_hidden()
                .flex()
                .items_center()
                .gap(px(12.0))
                .pr(px(12.0))
                .cursor_pointer()
                .hover(move |s| s.bg(theme.bg_hover))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.open_playlist(pl_id.clone(), cx);
                    }),
                )
                .child(render_cover(app, &cover_url, 56.0, 0.0, &name, None))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .truncate()
                                .child(name),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(theme.text_muted)
                                .child(format!("{count} songs")),
                        ),
                ),
        );
    }

    if let Some(feed) = &app.home_feed {
        let remaining = 6usize.saturating_sub(1 + app.library.playlists.len().min(3));
        for mix in feed.top_mixes.iter().take(remaining) {
            let artist_id = mix.artist_id.clone();
            let artist_name = mix.artist_name.clone();
            let title = mix.title.clone();
            let accent = hex_color_or(&mix.accent_color, theme.accent);
            grid = grid.child(
                div()
                    .w(px(230.0))
                    .h(px(56.0))
                    .rounded(px(10.0))
                    .bg(theme.bg_card)
                    .border_1()
                    .border_color(theme.stroke)
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .pr(px(12.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(theme.bg_hover))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.open_station(
                                artist_id.clone(),
                                artist_name.clone(),
                                "mix",
                                false,
                                cx,
                            );
                        }),
                    )
                    .child(render_cover(
                        app,
                        &mix.image,
                        56.0,
                        0.0,
                        &title,
                        Some(accent),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text_primary)
                                    .truncate()
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(theme.text_muted)
                                    .child("Mix"),
                            ),
                    ),
            );
        }
    }

    grid
}

fn render_mix_grid(
    app: &PulsePlayApp,
    mixes: &[MixCard],
    cx: &mut Context<PulsePlayApp>,
) -> Div {
    let theme = app.theme;
    let mut row = div().flex().flex_wrap().gap(px(14.0));
    for mix in mixes.iter().take(8) {
        let accent = hex_color_or(&mix.accent_color, theme.accent);
        let artist_id = mix.artist_id.clone();
        let artist_name = mix.artist_name.clone();
        row = row.child(
            div()
                .w(px(172.0))
                .p(px(12.0))
                .rounded(px(12.0))
                .bg(theme.bg_card)
                .border_1()
                .border_color(theme.stroke)
                .flex()
                .flex_col()
                .gap(px(8.0))
                .cursor_pointer()
                .hover(move |s| s.bg(theme.bg_hover).border_color(theme.stroke_strong))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.open_station(
                            artist_id.clone(),
                            artist_name.clone(),
                            "mix",
                            false,
                            cx,
                        );
                    }),
                )
                .child(
                    div()
                        .relative()
                        .w(px(148.0))
                        .h(px(148.0))
                        .rounded(px(8.0))
                        .overflow_hidden()
                        .child(render_cover(
                            app,
                            &mix.image,
                            148.0,
                            8.0,
                            &mix.title,
                            Some(accent),
                        ))
                        .child(
                            div()
                                .absolute()
                                .bottom_0()
                                .left_0()
                                .right_0()
                                .h(px(5.0))
                                .bg(accent),
                        ),
                )
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .truncate()
                        .child(mix.title.clone()),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.text_muted)
                        .truncate()
                        .child(mix.subtitle.clone()),
                ),
        );
    }
    row
}

pub fn showcase_matches_filter(filter: HomeFilter, region: &str) -> bool {
    match filter {
        HomeFilter::All | HomeFilter::Mixes => true,
        HomeFilter::Arab => {
            region.is_empty()
                || region.eq_ignore_ascii_case("all")
                || region.eq_ignore_ascii_case("arab")
        }
        HomeFilter::Global => {
            region.is_empty()
                || region.eq_ignore_ascii_case("all")
                || region.eq_ignore_ascii_case("global")
        }
        HomeFilter::Stations | HomeFilter::Artists => false,
    }
}

fn render_station_grid(
    app: &PulsePlayApp,
    stations: &[StationCard],
    cx: &mut Context<PulsePlayApp>,
) -> Div {
    let theme = app.theme;
    let mut row = div().flex().flex_wrap().gap(px(14.0));
    for st in stations.iter().take(8) {
        let pastel = hex_color_or(&st.bg_color, theme.secondary);
        let artist_id = st.artist_id.clone();
        let artist_name = st.artist_name.clone();
        let play_artist_id = st.artist_id.clone();
        let play_artist_name = st.artist_name.clone();

        let mut trio = div()
            .relative()
            .w(px(136.0))
            .h(px(76.0))
            .flex()
            .items_center()
            .justify_center();

        if !st.left_image.is_empty() {
            trio = trio.child(
                div()
                    .absolute()
                    .left(px(4.0))
                    .top(px(12.0))
                    .rounded_full()
                    .border_2()
                    .border_color(pastel)
                    .child(render_cover(
                        app,
                        &st.left_image,
                        50.0,
                        25.0,
                        &st.artist_name,
                        Some(theme.bg_elevated),
                    )),
            );
        }

        if !st.right_image.is_empty() {
            trio = trio.child(
                div()
                    .absolute()
                    .right(px(4.0))
                    .top(px(12.0))
                    .rounded_full()
                    .border_2()
                    .border_color(pastel)
                    .child(render_cover(
                        app,
                        &st.right_image,
                        50.0,
                        25.0,
                        &st.artist_name,
                        Some(theme.bg_elevated),
                    )),
            );
        }

        trio = trio.child(
            div()
                .relative()
                .rounded_full()
                .border_2()
                .border_color(pastel)
                .child(render_cover(
                    app,
                    &st.center_image,
                    72.0,
                    36.0,
                    &st.artist_name,
                    Some(theme.bg_elevated),
                )),
        );

        row = row.child(
            div()
                .w(px(172.0))
                .p(px(12.0))
                .rounded(px(12.0))
                .bg(theme.bg_card)
                .border_1()
                .border_color(theme.stroke)
                .flex()
                .flex_col()
                .gap(px(8.0))
                .cursor_pointer()
                .hover(move |s| s.bg(theme.bg_hover).border_color(theme.stroke_strong))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.open_station(
                            artist_id.clone(),
                            artist_name.clone(),
                            "radio",
                            false,
                            cx,
                        );
                    }),
                )
                .child(
                    div()
                        .relative()
                        .w(px(148.0))
                        .h(px(148.0))
                        .p(px(8.0))
                        .rounded(px(8.0))
                        .bg(pastel)
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .w(px(8.0))
                                        .h(px(8.0))
                                        .rounded_full()
                                        .bg(theme.bg_outer),
                                )
                                .child(
                                    div()
                                        .px(px(7.0))
                                        .py(px(1.5))
                                        .rounded_full()
                                        .bg(theme.bg_outer)
                                        .text_size(px(9.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.text_primary)
                                        .child("RADIO"),
                                ),
                        )
                        .child(trio)
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(6.0))
                                        .bg(rgba(0x090a0fb0))
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.text_primary)
                                        .truncate()
                                        .child(st.artist_name.clone()),
                                )
                                .child(
                                    div()
                                        .w(px(26.0))
                                        .h(px(26.0))
                                        .flex_none()
                                        .rounded_full()
                                        .bg(theme.accent)
                                        .text_color(theme.accent_fg)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::BOLD)
                                        .hover(move |s| s.bg(theme.accent_hover))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.open_station(
                                                    play_artist_id.clone(),
                                                    play_artist_name.clone(),
                                                    "radio",
                                                    true,
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("▶"),
                                ),
                        ),
                )
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .truncate()
                        .child(st.title.clone()),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.text_muted)
                        .truncate()
                        .child(st.subtitle.clone()),
                ),
        );
    }
    row
}

fn render_showcase_grid(
    app: &PulsePlayApp,
    items: &[&ShowcaseCard],
    cx: &mut Context<PulsePlayApp>,
) -> Div {
    let theme = app.theme;
    let mut grid = div().flex().flex_wrap().gap(px(14.0));
    for item in items.iter().take(6) {
        let accent = hex_color_or(&item.accent_color, theme.accent);
        let artist_id = item.artist_id.clone();
        let title_open = item.title.clone();
        let kind_open: &'static str = if item.kind == "mix" { "mix" } else { "radio" };
        let artist_id_play = item.artist_id.clone();
        let title_play = item.title.clone();

        let mut card = div()
            .relative()
            .w(px(286.0))
            .h(px(174.0))
            .rounded(px(14.0))
            .bg(theme.bg_card)
            .border_1()
            .border_color(theme.stroke)
            .overflow_hidden()
            .cursor_pointer()
            .hover(move |s| s.border_color(theme.stroke_strong))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.open_station(
                        artist_id.clone(),
                        title_open.clone(),
                        kind_open,
                        false,
                        cx,
                    );
                }),
            );

        if let Some(bg_img) = app.cover_image(&item.image) {
            card = card.child(
                img(bg_img)
                    .absolute()
                    .inset_0()
                    .w_full()
                    .h_full()
                    .object_fit(ObjectFit::Cover),
            );
        }

        card = card
            .child(div().absolute().inset_0().bg(rgba(0x080a12c8)))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(4.0))
                    .bg(accent),
            )
            .child(
                div()
                    .relative()
                    .size_full()
                    .p(px(16.0))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(render_cover(
                                app,
                                &item.image,
                                50.0,
                                8.0,
                                &item.title,
                                Some(accent),
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(accent)
                                            .truncate()
                                            .child(item.kicker.to_uppercase()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(16.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.text_primary)
                                            .truncate()
                                            .child(item.title.clone()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(12.0))
                                    .text_color(theme.text_secondary)
                                    .truncate()
                                    .child(item.subtitle.clone()),
                            )
                            .child(
                                div()
                                    .w(px(38.0))
                                    .h(px(38.0))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(theme.accent)
                                    .text_color(theme.accent_fg)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::BOLD)
                                    .hover(move |s| s.bg(theme.accent_hover))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.open_station(
                                                artist_id_play.clone(),
                                                title_play.clone(),
                                                kind_open,
                                                true,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child("▶"),
                            ),
                    ),
            );

        grid = grid.child(card);
    }
    grid
}

fn render_playlist_card_grid(
    app: &PulsePlayApp,
    playlists: &[Playlist],
    cx: &mut Context<PulsePlayApp>,
) -> Div {
    let theme = app.theme;
    let mut grid = div().flex().flex_wrap().gap(px(14.0));
    for pl in playlists.iter().take(12) {
        let pid = pl.id.clone();
        let cover_url = if !pl.image.is_empty() {
            pl.image.clone()
        } else {
            pl.tracks
                .first()
                .map(|t| t.image.clone())
                .unwrap_or_default()
        };
        let count = pl.tracks.len();
        let tracks_play = pl.tracks.clone();

        grid = grid.child(
            div()
                .w(px(172.0))
                .p(px(12.0))
                .rounded(px(12.0))
                .bg(theme.bg_card)
                .border_1()
                .border_color(theme.stroke)
                .flex()
                .flex_col()
                .gap(px(8.0))
                .cursor_pointer()
                .hover(move |s| s.bg(theme.bg_hover).border_color(theme.stroke_strong))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.open_playlist(pid.clone(), cx);
                    }),
                )
                .child(render_cover(app, &cover_url, 148.0, 8.0, &pl.name, None))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.text_primary)
                                        .truncate()
                                        .child(pl.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(theme.text_muted)
                                        .child(format!(
                                            "{count} {}",
                                            if count == 1 { "song" } else { "songs" }
                                        )),
                                ),
                        )
                        .when(!tracks_play.is_empty(), |el| {
                            el.child(
                                div()
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(theme.accent)
                                    .text_color(theme.accent_fg)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::BOLD)
                                    .hover(move |s| s.bg(theme.accent_hover))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.play_from_list(tracks_play.clone(), 0, cx);
                                        }),
                                    )
                                    .child("▶"),
                            )
                        }),
                ),
        );
    }
    grid
}

fn render_track_card_grid(
    app: &PulsePlayApp,
    tracks: &[Track],
    limit: usize,
    cx: &mut Context<PulsePlayApp>,
) -> Div {
    let theme = app.theme;
    let queue_all: Vec<Track> = tracks.to_vec();
    let mut grid = div().flex().flex_wrap().gap(px(14.0));
    for (idx, track) in tracks.iter().take(limit).enumerate() {
        let is_current = app
            .current_track()
            .map(|t| t.id == track.id)
            .unwrap_or(false);
        let q_clone = queue_all.clone();
        let track_for_add = track.clone();
        let artist_id = track.artist_id.clone();
        let artist_name = track.artist.clone();

        grid = grid.child(
            div()
                .w(px(172.0))
                .p(px(12.0))
                .rounded(px(12.0))
                .bg(if is_current {
                    theme.accent_tint
                } else {
                    theme.bg_card
                })
                .border_1()
                .border_color(if is_current {
                    theme.accent
                } else {
                    theme.stroke
                })
                .flex()
                .flex_col()
                .gap(px(8.0))
                .cursor_pointer()
                .hover(move |s| s.bg(theme.bg_hover).border_color(theme.stroke_strong))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.play_from_list(q_clone.clone(), idx, cx);
                    }),
                )
                .child(render_cover(app, &track.image, 148.0, 8.0, &track.title, None))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if is_current {
                                    theme.accent
                                } else {
                                    theme.text_primary
                                })
                                .truncate()
                                .child(track.title.clone()),
                        )
                        .child(
                            div()
                                .w(px(24.0))
                                .h(px(24.0))
                                .flex_none()
                                .rounded_full()
                                .bg(theme.bg_elevated)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(13.0))
                                .text_color(theme.text_secondary)
                                .hover(move |s| s.bg(theme.accent).text_color(theme.accent_fg))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.open_add_to_playlist_modal(
                                            track_for_add.clone(),
                                            window,
                                            cx,
                                        );
                                    }),
                                )
                                .child("+"),
                        ),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.text_muted)
                        .truncate()
                        .hover(move |s| s.text_color(theme.text_primary))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.open_artist(artist_id.clone(), artist_name.clone(), cx);
                            }),
                        )
                        .child(track.artist.clone()),
                ),
        );
    }
    grid
}

fn render_artist_grid(
    app: &PulsePlayApp,
    artists: &[Artist],
    limit: usize,
    cx: &mut Context<PulsePlayApp>,
) -> Div {
    let theme = app.theme;
    let mut grid = div().flex().flex_wrap().gap(px(14.0));
    for artist in artists.iter().take(limit) {
        let id = artist.id.clone();
        let name = artist.name.clone();
        grid = grid.child(
            div()
                .w(px(164.0))
                .p(px(12.0))
                .rounded(px(12.0))
                .bg(theme.bg_card)
                .border_1()
                .border_color(theme.stroke)
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.0))
                .cursor_pointer()
                .hover(move |s| s.bg(theme.bg_hover).border_color(theme.stroke_strong))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.open_artist(id.clone(), name.clone(), cx);
                    }),
                )
                .child(render_cover(app, &artist.image, 132.0, 66.0, &artist.name, None))
                .child(
                    div()
                        .w_full()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .truncate()
                        .child(artist.name.clone()),
                )
                .child(
                    div()
                        .w_full()
                        .text_size(px(11.5))
                        .text_color(theme.text_muted)
                        .truncate()
                        .child(format_fans(artist.fans)),
                ),
        );
    }
    grid
}

fn render_album_grid(
    app: &PulsePlayApp,
    albums: &[AlbumSummary],
    limit: usize,
    cx: &mut Context<PulsePlayApp>,
) -> Div {
    let theme = app.theme;
    let mut grid = div().flex().flex_wrap().gap(px(14.0));
    for album in albums.iter().take(limit) {
        let id = album.id.clone();
        grid = grid.child(
            div()
                .w(px(172.0))
                .p(px(12.0))
                .rounded(px(12.0))
                .bg(theme.bg_card)
                .border_1()
                .border_color(theme.stroke)
                .flex()
                .flex_col()
                .gap(px(8.0))
                .cursor_pointer()
                .hover(move |s| s.bg(theme.bg_hover).border_color(theme.stroke_strong))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.open_album(id.clone(), cx);
                    }),
                )
                .child(render_cover(app, &album.image, 148.0, 8.0, &album.title, None))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .truncate()
                        .child(album.title.clone()),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.text_muted)
                        .truncate()
                        .child(album.artist.clone()),
                ),
        );
    }
    grid
}

pub fn render_track_table(
    app: &PulsePlayApp,
    tracks: &[Track],
    playlist_id_for_remove: Option<&str>,
    cx: &mut Context<PulsePlayApp>,
) -> Div {
    let theme = app.theme;
    let all_tracks = tracks.to_vec();
    let playing_id = app.current_track().map(|t| t.id.clone());
    let is_playing = app.audio_snap.state == PlaybackState::Playing;

    let mut table = div().flex().flex_col().w_full().gap(px(2.0)).child(
        div()
            .flex()
            .items_center()
            .px(px(12.0))
            .py(px(8.0))
            .border_b_1()
            .border_color(theme.stroke)
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.text_muted)
            .child(div().w(px(34.0)).child("#"))
            .child(div().flex_1().min_w_0().child("TITLE"))
            .child(div().w(px(200.0)).px(px(8.0)).child("ALBUM"))
            .child(div().w(px(108.0)).child(""))
            .child(div().w(px(54.0)).flex().justify_end().child("TIME")),
    );

    for (idx, track) in tracks.iter().enumerate() {
        let is_current = playing_id.as_deref() == Some(track.id.as_str());
        let is_liked = app.is_liked(&track.id);
        let q_clone = all_tracks.clone();
        let track_like = track.clone();
        let track_add = track.clone();
        let artist_id = track.artist_id.clone();
        let artist_name = track.artist.clone();

        let num_cell = if is_current && is_playing {
            let b0 = (4.0 + app.audio_snap.bands[1] * 12.0).clamp(4.0, 16.0);
            let b1 = (5.0 + app.audio_snap.bands[3] * 13.0).clamp(5.0, 17.0);
            let b2 = (4.0 + app.audio_snap.bands[5] * 11.0).clamp(4.0, 15.0);
            div()
                .w(px(34.0))
                .h(px(18.0))
                .flex()
                .items_end()
                .gap(px(2.5))
                .child(div().w(px(3.0)).h(px(b0)).rounded(px(1.5)).bg(theme.accent))
                .child(div().w(px(3.0)).h(px(b1)).rounded(px(1.5)).bg(theme.accent))
                .child(div().w(px(3.0)).h(px(b2)).rounded(px(1.5)).bg(theme.accent))
        } else {
            div()
                .w(px(34.0))
                .text_size(px(12.5))
                .text_color(if is_current {
                    theme.accent
                } else {
                    theme.text_muted
                })
                .child(format!("{}", idx + 1))
        };

        let mut actions = div()
            .w(px(108.0))
            .flex()
            .items_center()
            .justify_end()
            .gap(px(6.0))
            .child(
                div()
                    .w(px(28.0))
                    .h(px(28.0))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(14.0))
                    .text_color(if is_liked {
                        theme.accent
                    } else {
                        theme.text_muted
                    })
                    .hover(move |s| s.bg(theme.bg_elevated).text_color(theme.accent))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_like(track_like.clone(), cx);
                        }),
                    )
                    .child(if is_liked { "♥" } else { "♡" }),
            )
            .child(
                div()
                    .w(px(28.0))
                    .h(px(28.0))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(15.0))
                    .text_color(theme.text_muted)
                    .hover(move |s| s.bg(theme.bg_elevated).text_color(theme.text_primary))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.open_add_to_playlist_modal(track_add.clone(), window, cx);
                        }),
                    )
                    .child("+"),
            );

        if let Some(pl_id) = playlist_id_for_remove {
            let pid = pl_id.to_string();
            let tid = track.id.clone();
            actions = actions.child(
                div()
                    .w(px(28.0))
                    .h(px(28.0))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(14.0))
                    .text_color(theme.text_muted)
                    .hover(move |s| s.bg(theme.bg_elevated).text_color(theme.danger))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.remove_track_from_playlist(pid.clone(), tid.clone(), cx);
                        }),
                    )
                    .child("×"),
            );
        }

        table = table.child(
            div()
                .flex()
                .items_center()
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(8.0))
                .bg(if is_current {
                    theme.accent_tint
                } else {
                    gpui::transparent_black()
                })
                .cursor_pointer()
                .hover(move |s| s.bg(theme.bg_hover))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.play_from_list(q_clone.clone(), idx, cx);
                    }),
                )
                .child(num_cell)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(render_cover(app, &track.image, 40.0, 6.0, &track.title, None))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if is_current {
                                            theme.accent
                                        } else {
                                            theme.text_primary
                                        })
                                        .truncate()
                                        .child(track.title.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(theme.text_secondary)
                                        .truncate()
                                        .hover(move |s| s.text_color(theme.text_primary))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.open_artist(
                                                    artist_id.clone(),
                                                    artist_name.clone(),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(track.artist.clone()),
                                ),
                        ),
                )
                .child(
                    div()
                        .w(px(200.0))
                        .px(px(8.0))
                        .text_size(px(12.5))
                        .text_color(theme.text_muted)
                        .truncate()
                        .child(track.album.clone()),
                )
                .child(actions)
                .child(
                    div()
                        .w(px(54.0))
                        .flex()
                        .justify_end()
                        .text_size(px(12.5))
                        .text_color(theme.text_muted)
                        .child(format_duration(track.duration_ms)),
                ),
        );
    }

    table
}

#[derive(Debug, Clone)]
pub enum SearchTopResult {
    Artist(Artist),
    Track(Track),
}

pub fn extract_top_result(res: &SearchResponse) -> Option<SearchTopResult> {
    if let Some(tr) = &res.top_result {
        if tr.kind.eq_ignore_ascii_case("artist") {
            if let Ok(artist) = serde_json::from_value::<Artist>(tr.item.clone()) {
                return Some(SearchTopResult::Artist(artist));
            }
        } else if let Ok(track) = serde_json::from_value::<Track>(tr.item.clone()) {
            return Some(SearchTopResult::Track(track));
        }
    }
    if let Some(track) = res.tracks.first() {
        return Some(SearchTopResult::Track(track.clone()));
    }
    res.artists.first().cloned().map(SearchTopResult::Artist)
}

fn render_search(app: &PulsePlayApp, cx: &mut Context<PulsePlayApp>) -> Div {
    let theme = app.theme;
    let mut root = div().flex().flex_col().w_full().p(px(22.0));

    if app.search_loading {
        return root.child(loading_state_box(
            &format!("Searching for \"{}\"...", app.search_query),
            theme,
        ));
    }

    if let Some(err) = &app.search_error {
        return root.child(empty_state_box(
            "Search failed",
            err,
            Some("Retry Search"),
            theme,
            Some(Box::new(|this, cx| {
                let q = this.search_query.clone();
                this.execute_search(q, cx);
            })),
            cx,
        ));
    }

    let Some(res) = &app.search_result else {
        return root.child(empty_state_box(
            "Search PulsePlay",
            "Type an artist, song, or album in the top bar and press Enter.",
            None,
            theme,
            None,
            cx,
        ));
    };

    if res.tracks.is_empty() && res.artists.is_empty() && res.albums.is_empty() {
        return root.child(empty_state_box(
            "No matching results",
            &format!(
                "Nothing matched \"{}\". Try a different spelling or another artist.",
                app.search_query
            ),
            None,
            theme,
            None,
            cx,
        ));
    }

    root = root.child(
        div()
            .text_size(px(22.0))
            .font_weight(FontWeight::BOLD)
            .text_color(theme.text_primary)
            .mb(px(16.0))
            .child(format!("Results for \"{}\"", app.search_query)),
    );

    let top_res = extract_top_result(res);
    if top_res.is_some() || !res.tracks.is_empty() {
        let mut top_split = div().flex().gap(px(16.0)).w_full();

        if let Some(top) = top_res {
            let top_card = match top {
                SearchTopResult::Artist(artist) => {
                    let open_id = artist.id.clone();
                    let open_name = artist.name.clone();
                    let play_id = artist.id.clone();
                    let play_name = artist.name.clone();
                    div()
                        .w(px(300.0))
                        .flex_none()
                        .p(px(18.0))
                        .rounded(px(14.0))
                        .bg(theme.bg_card)
                        .border_1()
                        .border_color(theme.stroke)
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.bg_hover).border_color(theme.stroke_strong))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.open_artist(open_id.clone(), open_name.clone(), cx);
                            }),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.accent)
                                .child("TOP RESULT"),
                        )
                        .child(render_cover(
                            app,
                            &artist.image,
                            96.0,
                            48.0,
                            &artist.name,
                            None,
                        ))
                        .child(
                            div()
                                .text_size(px(20.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.text_primary)
                                .truncate()
                                .child(artist.name.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .px(px(9.0))
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(theme.accent_tint)
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.accent)
                                        .child("Artist"),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(theme.text_secondary)
                                        .truncate()
                                        .child(format_fans(artist.fans)),
                                ),
                        )
                        .child(
                            div()
                                .mt(px(4.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .px(px(16.0))
                                        .py(px(8.0))
                                        .rounded_full()
                                        .bg(theme.accent)
                                        .text_color(theme.accent_fg)
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .hover(move |s| s.bg(theme.accent_hover))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.play_artist_top_tracks(
                                                    play_id.clone(),
                                                    play_name.clone(),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("▶ Play"),
                                )
                                .child(
                                    div()
                                        .px(px(12.0))
                                        .py(px(8.0))
                                        .rounded_full()
                                        .bg(theme.bg_elevated)
                                        .border_1()
                                        .border_color(theme.stroke)
                                        .text_color(theme.text_secondary)
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child("Open Artist"),
                                ),
                        )
                }
                SearchTopResult::Track(top_track) => {
                    let play_all = if res.tracks.is_empty() {
                        vec![top_track.clone()]
                    } else {
                        res.tracks.clone()
                    };
                    let start_idx = play_all
                        .iter()
                        .position(|t| t.id == top_track.id)
                        .unwrap_or(0);
                    let top_title = top_track.title.clone();
                    let top_artist = top_track.artist.clone();
                    let top_image = top_track.image.clone();
                    let artist_id = top_track.artist_id.clone();
                    let artist_name = top_track.artist.clone();

                    div()
                        .w(px(300.0))
                        .flex_none()
                        .p(px(18.0))
                        .rounded(px(14.0))
                        .bg(theme.bg_card)
                        .border_1()
                        .border_color(theme.stroke)
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.bg_hover).border_color(theme.stroke_strong))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.play_from_list(play_all.clone(), start_idx, cx);
                            }),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.accent)
                                .child("TOP RESULT"),
                        )
                        .child(render_cover(app, &top_image, 96.0, 10.0, &top_title, None))
                        .child(
                            div()
                                .text_size(px(20.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.text_primary)
                                .truncate()
                                .child(top_title),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .px(px(9.0))
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(theme.bg_elevated)
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.text_secondary)
                                        .child("Song"),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(theme.text_secondary)
                                        .truncate()
                                        .hover(move |s| s.text_color(theme.text_primary))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.open_artist(
                                                    artist_id.clone(),
                                                    artist_name.clone(),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(top_artist),
                                ),
                        )
                        .child(
                            div()
                                .mt(px(4.0))
                                .px(px(16.0))
                                .py(px(8.0))
                                .rounded_full()
                                .bg(theme.accent)
                                .text_color(theme.accent_fg)
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .w(px(96.0))
                                .flex()
                                .justify_center()
                                .child("▶ Play"),
                        )
                }
            };
            top_split = top_split.child(top_card);
        }

        if !res.tracks.is_empty() {
            let top_tracks_preview: Vec<Track> = res.tracks.iter().take(4).cloned().collect();
            top_split = top_split.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(render_track_table(app, &top_tracks_preview, None, cx)),
            );
        }

        root = root.child(top_split);
    }

    if !res.artists.is_empty() {
        root = root
            .child(section_header("Artists", None, theme))
            .child(render_artist_grid(app, &res.artists, 8, cx));
    }

    if !res.albums.is_empty() {
        root = root
            .child(section_header("Albums", None, theme))
            .child(render_album_grid(app, &res.albums, 8, cx));
    }

    if res.tracks.len() > 4 {
        root = root
            .child(section_header("All songs", None, theme))
            .child(render_track_table(app, &res.tracks, None, cx));
    }

    root
}

fn render_hero_header(
    cover: Div,
    kicker: &str,
    title: &str,
    meta: String,
    actions: Div,
    theme: ThemePalette,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .mb(px(18.0))
        .child(
            div()
                .flex()
                .items_end()
                .gap(px(20.0))
                .child(cover)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.accent)
                                .child(kicker.to_string()),
                        )
                        .child(
                            div()
                                .text_size(px(30.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.text_primary)
                                .truncate()
                                .child(title.to_string()),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(theme.text_secondary)
                                .child(meta),
                        ),
                ),
        )
        .child(actions)
}

fn primary_action_btn(
    label: &str,
    theme: ThemePalette,
    on_click: impl Fn(&mut PulsePlayApp, &mut Context<PulsePlayApp>) + 'static,
    cx: &mut Context<PulsePlayApp>,
) -> Div {
    div()
        .px(px(20.0))
        .py(px(10.0))
        .rounded_full()
        .bg(theme.accent)
        .text_color(theme.accent_fg)
        .text_size(px(13.5))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(move |s| s.bg(theme.accent_hover))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| on_click(this, cx)),
        )
        .child(label.to_string())
}

fn secondary_action_btn(
    label: &str,
    theme: ThemePalette,
    on_click: impl Fn(&mut PulsePlayApp, &mut Context<PulsePlayApp>) + 'static,
    cx: &mut Context<PulsePlayApp>,
) -> Div {
    div()
        .px(px(16.0))
        .py(px(9.0))
        .rounded_full()
        .bg(theme.bg_elevated)
        .border_1()
        .border_color(theme.stroke)
        .text_color(theme.text_primary)
        .text_size(px(13.0))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(move |s| s.bg(theme.bg_hover).border_color(theme.stroke_strong))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| on_click(this, cx)),
        )
        .child(label.to_string())
}

fn render_liked(app: &PulsePlayApp, cx: &mut Context<PulsePlayApp>) -> Div {
    let theme = app.theme;
    let tracks = app.library.liked_tracks.clone();
    let count = tracks.len();
    let meta = format!(
        "Your Library · {} {} · {}",
        count,
        if count == 1 { "song" } else { "songs" },
        format_total_duration(&tracks)
    );
    let cover = div()
        .w(px(160.0))
        .h(px(160.0))
        .flex_none()
        .rounded(px(14.0))
        .bg(theme.accent)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(54.0))
        .text_color(theme.accent_fg)
        .child("♥");

    let tracks_play = tracks.clone();
    let tracks_shuffle = tracks.clone();
    let actions = div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(primary_action_btn(
            "▶ Play",
            theme,
            move |this, cx| {
                if !tracks_play.is_empty() {
                    this.play_from_list(tracks_play.clone(), 0, cx);
                }
            },
            cx,
        ))
        .child(secondary_action_btn(
            "⇄ Shuffle",
            theme,
            move |this, cx| {
                if !tracks_shuffle.is_empty() {
                    this.shuffle_enabled = true;
                    this.play_from_list(tracks_shuffle.clone(), 0, cx);
                }
            },
            cx,
        ));

    let mut root = div()
        .flex()
        .flex_col()
        .w_full()
        .p(px(22.0))
        .child(render_hero_header(
            cover,
            "PLAYLIST",
            "Liked Songs",
            meta,
            actions,
            theme,
        ));

    if tracks.is_empty() {
        root = root.child(empty_state_box(
            "No liked songs yet",
            "Tap the heart icon on any track to save your favorites here.",
            Some("Explore Home"),
            theme,
            Some(Box::new(|this, cx| {
                this.route = ViewRoute::Home;
                cx.notify();
            })),
            cx,
        ));
    } else {
        root = root.child(render_track_table(app, &tracks, None, cx));
    }

    root
}

fn render_history(app: &PulsePlayApp, cx: &mut Context<PulsePlayApp>) -> Div {
    let theme = app.theme;
    let tracks: Vec<Track> = app
        .history
        .recent_tracks
        .iter()
        .map(|r| r.to_track())
        .collect();
    let count = tracks.len();
    let meta = format!(
        "Listening History · {} {}",
        count,
        if count == 1 { "song" } else { "songs" }
    );
    let cover = div()
        .w(px(160.0))
        .h(px(160.0))
        .flex_none()
        .rounded(px(14.0))
        .bg(theme.bg_elevated)
        .border_1()
        .border_color(theme.stroke_strong)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(54.0))
        .text_color(theme.accent)
        .child("◷");

    let tracks_play = tracks.clone();
    let tracks_shuffle = tracks.clone();
    let mut actions = div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(primary_action_btn(
            "▶ Play",
            theme,
            move |this, cx| {
                if !tracks_play.is_empty() {
                    this.play_from_list(tracks_play.clone(), 0, cx);
                }
            },
            cx,
        ))
        .child(secondary_action_btn(
            "⇄ Shuffle",
            theme,
            move |this, cx| {
                if !tracks_shuffle.is_empty() {
                    this.shuffle_enabled = true;
                    this.play_from_list(tracks_shuffle.clone(), 0, cx);
                }
            },
            cx,
        ));

    if !tracks.is_empty() {
        actions = actions.child(
            div()
                .ml_auto()
                .px(px(14.0))
                .py(px(9.0))
                .rounded_full()
                .bg(theme.bg_elevated)
                .border_1()
                .border_color(theme.stroke)
                .text_color(theme.text_secondary)
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .hover(move |s| {
                    s.bg(theme.danger)
                        .border_color(theme.danger)
                        .text_color(theme.accent_fg)
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.clear_listening_history(cx);
                    }),
                )
                .child("Clear History"),
        );
    }

    let mut root = div()
        .flex()
        .flex_col()
        .w_full()
        .p(px(22.0))
        .child(render_hero_header(
            cover,
            "HISTORY",
            "Recently Played",
            meta,
            actions,
            theme,
        ));

    if tracks.is_empty() {
        root = root.child(empty_state_box(
            "No listening history yet",
            "Songs you play in PulsePlay appear here automatically so you can jump back in.",
            Some("Explore Home"),
            theme,
            Some(Box::new(|this, cx| {
                this.route = ViewRoute::Home;
                cx.notify();
            })),
            cx,
        ));
    } else {
        root = root.child(render_track_table(app, &tracks, None, cx));
    }

    root
}

fn render_playlist(app: &PulsePlayApp, playlist_id: &str, cx: &mut Context<PulsePlayApp>) -> Div {
    let theme = app.theme;
    let Some(pl) = app.library.playlists.iter().find(|p| p.id == playlist_id) else {
        return div().p(px(22.0)).child(empty_state_box(
            "Playlist not found",
            "This playlist may have been deleted.",
            Some("Back to Home"),
            theme,
            Some(Box::new(|this, cx| {
                this.route = ViewRoute::Home;
                cx.notify();
            })),
            cx,
        ));
    };

    let cover_url = if !pl.image.is_empty() {
        pl.image.clone()
    } else {
        pl.tracks
            .first()
            .map(|t| t.image.clone())
            .unwrap_or_default()
    };
    let count = pl.tracks.len();
    let owner = if pl.owner.is_empty() {
        "PulsePlay"
    } else {
        pl.owner.as_str()
    };
    let meta = format!(
        "{owner} · {} {} · {}",
        count,
        if count == 1 { "song" } else { "songs" },
        format_total_duration(&pl.tracks)
    );
    let cover = render_cover(app, &cover_url, 160.0, 14.0, &pl.name, None);

    let filter_query = app.playlist_filter_query.trim();
    let is_filtering = !filter_query.is_empty();
    let filtered_tracks = if is_filtering {
        library_ops::filter_tracks(&pl.tracks, filter_query)
    } else {
        pl.tracks.clone()
    };

    let tracks_play = filtered_tracks.clone();
    let tracks_shuffle = filtered_tracks.clone();
    let edit_id = pl.id.clone();
    let edit_name = pl.name.clone();
    let edit_desc = pl.description.clone();
    let del_id = pl.id.clone();
    let del_name = pl.name.clone();
    let del_count = count;

    let actions = div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(primary_action_btn(
            "▶ Play",
            theme,
            move |this, cx| {
                if !tracks_play.is_empty() {
                    this.play_from_list(tracks_play.clone(), 0, cx);
                }
            },
            cx,
        ))
        .child(secondary_action_btn(
            "⇄ Shuffle",
            theme,
            move |this, cx| {
                if !tracks_shuffle.is_empty() {
                    this.shuffle_enabled = true;
                    this.play_from_list(tracks_shuffle.clone(), 0, cx);
                }
            },
            cx,
        ))
        .child(
            div()
                .px(px(16.0))
                .py(px(9.0))
                .rounded_full()
                .bg(theme.bg_elevated)
                .border_1()
                .border_color(theme.stroke)
                .text_color(theme.text_primary)
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .hover(move |s| s.bg(theme.bg_hover).border_color(theme.stroke_strong))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.open_edit_playlist_modal(
                            edit_id.clone(),
                            edit_name.clone(),
                            edit_desc.clone(),
                            window,
                            cx,
                        );
                    }),
                )
                .child("Edit Details"),
        )
        .child(
            div()
                .ml_auto()
                .px(px(14.0))
                .py(px(9.0))
                .rounded_full()
                .bg(theme.bg_elevated)
                .border_1()
                .border_color(theme.danger)
                .text_color(theme.danger)
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .hover(move |s| s.bg(theme.danger).text_color(theme.accent_fg))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.open_delete_playlist_confirm(
                            del_id.clone(),
                            del_name.clone(),
                            del_count,
                            cx,
                        );
                    }),
                )
                .child("Delete Playlist"),
        );

    let mut root = div()
        .flex()
        .flex_col()
        .w_full()
        .p(px(22.0))
        .child(render_hero_header(
            cover,
            "PLAYLIST",
            &pl.name,
            meta,
            actions,
            theme,
        ));

    if !pl.description.trim().is_empty() {
        root = root.child(
            div()
                .mb(px(14.0))
                .text_size(px(13.0))
                .text_color(theme.text_secondary)
                .child(pl.description.clone()),
        );
    }

    if pl.tracks.is_empty() {
        root = root.child(empty_state_box(
            "This playlist is empty",
            "Search for songs or browse Home and tap + on any track to add it here.",
            Some("Browse Home"),
            theme,
            Some(Box::new(|this, cx| {
                this.route = ViewRoute::Home;
                cx.notify();
            })),
            cx,
        ));
    } else {
        let mut filter_bar = div()
            .mb(px(14.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .w(px(340.0))
                    .relative()
                    .flex()
                    .items_center()
                    .child(app.playlist_filter_input.clone())
                    .when(is_filtering, |el| {
                        el.child(
                            div()
                                .absolute()
                                .right(px(8.0))
                                .w(px(22.0))
                                .h(px(22.0))
                                .rounded_full()
                                .bg(theme.bg_hover)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(12.0))
                                .text_color(theme.text_secondary)
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.clear_playlist_filter(cx);
                                    }),
                                )
                                .child("×"),
                        )
                    }),
            );

        if is_filtering {
            filter_bar = filter_bar.child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.text_muted)
                    .child(format!(
                        "Showing {} of {} {}",
                        filtered_tracks.len(),
                        count,
                        if count == 1 { "track" } else { "tracks" }
                    )),
            );
        }

        root = root.child(filter_bar);

        if filtered_tracks.is_empty() {
            root = root.child(empty_state_box(
                "No tracks match your filter",
                &format!("Nothing in \"{}\" matched \"{filter_query}\".", pl.name),
                Some("Clear Filter"),
                theme,
                Some(Box::new(|this, cx| this.clear_playlist_filter(cx))),
                cx,
            ));
        } else {
            root = root.child(render_track_table(app, &filtered_tracks, Some(&pl.id), cx));
        }
    }

    root
}

fn render_artist(app: &PulsePlayApp, cx: &mut Context<PulsePlayApp>) -> Div {
    let theme = app.theme;
    let mut root = div().flex().flex_col().w_full().p(px(22.0));

    if app.detail_loading {
        return root.child(loading_state_box("Loading artist profile...", theme));
    }
    if let Some(err) = &app.detail_error {
        return root.child(empty_state_box("Could not load artist", err, None, theme, None, cx));
    }
    let Some(artist) = &app.active_artist else {
        return root;
    };

    let cover = render_cover(app, &artist.image, 160.0, 80.0, &artist.name, None);
    let tracks_play = artist.top_tracks.clone();
    let tracks_shuffle = artist.top_tracks.clone();
    let radio_id = artist.id.clone();
    let radio_name = artist.name.clone();

    let actions = div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(primary_action_btn(
            "▶ Play",
            theme,
            move |this, cx| {
                if !tracks_play.is_empty() {
                    this.play_from_list(tracks_play.clone(), 0, cx);
                }
            },
            cx,
        ))
        .child(secondary_action_btn(
            "⇄ Shuffle",
            theme,
            move |this, cx| {
                if !tracks_shuffle.is_empty() {
                    this.shuffle_enabled = true;
                    this.play_from_list(tracks_shuffle.clone(), 0, cx);
                }
            },
            cx,
        ))
        .child(secondary_action_btn(
            "Start Artist Radio",
            theme,
            move |this, cx| {
                this.open_station(radio_id.clone(), radio_name.clone(), "radio", true, cx);
            },
            cx,
        ));

    root = root.child(render_hero_header(
        cover,
        "VERIFIED ARTIST",
        &artist.name,
        format!(
            "{} · {} albums",
            format_fans(artist.fans),
            artist.album_count
        ),
        actions,
        theme,
    ));

    if !artist.top_tracks.is_empty() {
        root = root
            .child(section_header("Popular", None, theme))
            .child(render_track_table(app, &artist.top_tracks, None, cx));
    }
    if !artist.albums.is_empty() {
        root = root
            .child(section_header("Discography", None, theme))
            .child(render_album_grid(app, &artist.albums, 12, cx));
    }
    if !artist.related_artists.is_empty() {
        root = root
            .child(section_header("Fans also like", None, theme))
            .child(render_artist_grid(app, &artist.related_artists, 10, cx));
    }

    root
}

fn render_album(app: &PulsePlayApp, cx: &mut Context<PulsePlayApp>) -> Div {
    let theme = app.theme;
    let mut root = div().flex().flex_col().w_full().p(px(22.0));

    if app.detail_loading {
        return root.child(loading_state_box("Loading album...", theme));
    }
    if let Some(err) = &app.detail_error {
        return root.child(empty_state_box("Could not load album", err, None, theme, None, cx));
    }
    let Some(album) = &app.active_album else {
        return root;
    };

    let cover = render_cover(app, &album.image, 160.0, 12.0, &album.title, None);
    let tracks_play = album.tracks.clone();
    let tracks_shuffle = album.tracks.clone();
    let artist_id = album.artist_id.clone();
    let artist_name = album.artist.clone();
    let artist_btn_label = format!("Open {}", album.artist);

    let actions = div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(primary_action_btn(
            "▶ Play",
            theme,
            move |this, cx| {
                if !tracks_play.is_empty() {
                    this.play_from_list(tracks_play.clone(), 0, cx);
                }
            },
            cx,
        ))
        .child(secondary_action_btn(
            "⇄ Shuffle",
            theme,
            move |this, cx| {
                if !tracks_shuffle.is_empty() {
                    this.shuffle_enabled = true;
                    this.play_from_list(tracks_shuffle.clone(), 0, cx);
                }
            },
            cx,
        ))
        .child(secondary_action_btn(
            &artist_btn_label,
            theme,
            move |this, cx| {
                this.open_artist(artist_id.clone(), artist_name.clone(), cx);
            },
            cx,
        ));

    let year = album.release_date.chars().take(4).collect::<String>();
    let meta = format!(
        "{} · {} · {} tracks · {}",
        album.artist,
        if year.is_empty() { "Album" } else { &year },
        album.tracks.len(),
        format_total_duration(&album.tracks)
    );

    root = root
        .child(render_hero_header(
            cover,
            "ALBUM",
            &album.title,
            meta,
            actions,
            theme,
        ))
        .child(render_track_table(app, &album.tracks, None, cx));

    root
}

fn render_station(app: &PulsePlayApp, cx: &mut Context<PulsePlayApp>) -> Div {
    let theme = app.theme;
    let mut root = div().flex().flex_col().w_full().p(px(22.0));

    if app.detail_loading {
        return root.child(loading_state_box("Building personalized station...", theme));
    }
    if let Some(err) = &app.detail_error {
        return root.child(empty_state_box("Could not load station", err, None, theme, None, cx));
    }
    let Some(station) = &app.active_station else {
        return root;
    };

    let cover = render_cover(app, &station.image, 160.0, 12.0, &station.title, None);
    let tracks_play = station.tracks.clone();
    let tracks_shuffle = station.tracks.clone();
    let artist_id = station.artist_id.clone();
    let artist_name = station.artist_name.clone();
    let artist_btn_label = format!("Open {}", station.artist_name);

    let actions = div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(primary_action_btn(
            "▶ Play",
            theme,
            move |this, cx| {
                if !tracks_play.is_empty() {
                    this.play_from_list(tracks_play.clone(), 0, cx);
                }
            },
            cx,
        ))
        .child(secondary_action_btn(
            "⇄ Shuffle",
            theme,
            move |this, cx| {
                if !tracks_shuffle.is_empty() {
                    this.shuffle_enabled = true;
                    this.play_from_list(tracks_shuffle.clone(), 0, cx);
                }
            },
            cx,
        ))
        .child(secondary_action_btn(
            &artist_btn_label,
            theme,
            move |this, cx| {
                this.open_artist(artist_id.clone(), artist_name.clone(), cx);
            },
            cx,
        ));

    let kicker = if station.kind == "mix" {
        "PERSONALIZED MIX"
    } else {
        "ARTIST RADIO"
    };

    root = root
        .child(render_hero_header(
            cover,
            kicker,
            &station.title,
            format!("{} · {} tracks", station.subtitle, station.tracks.len()),
            actions,
            theme,
        ))
        .child(render_track_table(app, &station.tracks, None, cx));

    root
}

fn render_theme_card(
    item: ThemePalette,
    is_active: bool,
    current_theme: ThemePalette,
    cx: &mut Context<PulsePlayApp>,
) -> Div {
    let id = item.id;
    div()
        .w(px(210.0))
        .p(px(14.0))
        .rounded(px(12.0))
        .bg(if is_active {
            current_theme.accent_tint
        } else {
            current_theme.bg_card
        })
        .border_1()
        .border_color(if is_active {
            current_theme.accent
        } else {
            current_theme.stroke
        })
        .flex()
        .flex_col()
        .gap(px(8.0))
        .cursor_pointer()
        .hover(move |s| {
            s.bg(current_theme.bg_hover)
                .border_color(current_theme.stroke_strong)
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                this.select_theme(id, cx);
            }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .w(px(18.0))
                                .h(px(18.0))
                                .rounded_full()
                                .bg(item.bg_outer)
                                .border_1()
                                .border_color(item.stroke_strong),
                        )
                        .child(
                            div()
                                .w(px(18.0))
                                .h(px(18.0))
                                .rounded_full()
                                .bg(item.accent),
                        )
                        .child(
                            div()
                                .w(px(18.0))
                                .h(px(18.0))
                                .rounded_full()
                                .bg(item.secondary),
                        ),
                )
                .child(if is_active {
                    div()
                        .px(px(8.0))
                        .py(px(2.0))
                        .rounded_full()
                        .bg(current_theme.accent)
                        .text_color(current_theme.accent_fg)
                        .text_size(px(10.5))
                        .font_weight(FontWeight::BOLD)
                        .child("ACTIVE")
                        .into_any_element()
                } else {
                    div().into_any_element()
                }),
        )
        .child(
            div()
                .text_size(px(13.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(current_theme.text_primary)
                .child(item.name),
        )
        .child(
            div()
                .text_size(px(11.5))
                .text_color(current_theme.text_muted)
                .child(item.subtitle),
        )
}

fn render_spotify_import_panel(app: &PulsePlayApp, cx: &mut Context<PulsePlayApp>) -> Div {
    let theme = app.theme;
    let busy = app.spotify_busy.is_some();
    let bulk_raw = app.spotify_bulk_input.read(cx).text();
    let detected_bulk = library_ops::extract_spotify_track_urls(&bulk_raw).len();

    let mut container = div().flex().flex_col().gap(px(14.0)).mt(px(14.0));

    if let Some(busy_msg) = &app.spotify_busy {
        container = container.child(loading_state_box(busy_msg, theme));
    } else if let Some((status_msg, is_err)) = &app.spotify_status {
        container = container.child(
            div()
                .w_full()
                .p(px(14.0))
                .rounded(px(12.0))
                .bg(theme.bg_card)
                .border_1()
                .border_color(if *is_err { theme.danger } else { theme.accent })
                .text_size(px(13.0))
                .text_color(if *is_err {
                    theme.danger
                } else {
                    theme.text_primary
                })
                .child(status_msg.clone()),
        );
    }

    let url_card = div()
        .p(px(18.0))
        .rounded(px(14.0))
        .bg(theme.bg_card)
        .border_1()
        .border_color(theme.stroke)
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_primary)
                .child("Public Spotify Playlist, Album, or Track URL"),
        )
        .child(
            div()
                .text_size(px(12.5))
                .text_color(theme.text_secondary)
                .child("Paste any public open.spotify.com link or spotify: URI — no login required."),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(div().flex_1().child(app.spotify_url_input.clone()))
                .child(primary_action_btn(
                    if busy { "Importing..." } else { "Import URL" },
                    theme,
                    |this, cx| this.submit_spotify_url_import(cx),
                    cx,
                )),
        );

    let bulk_hint = if detected_bulk > 0 {
        format!(
            "{detected_bulk} valid Spotify track {} detected — ready to add to Liked Songs.",
            if detected_bulk == 1 { "link" } else { "links" }
        )
    } else {
        "Tip: Open Liked Songs in Spotify Desktop, press Ctrl+A then Ctrl+C, and paste here."
            .to_string()
    };

    let bulk_card = div()
        .p(px(18.0))
        .rounded(px(14.0))
        .bg(theme.bg_card)
        .border_1()
        .border_color(theme.stroke)
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_primary)
                .child("Bulk Track Links (Liked Songs)"),
        )
        .child(
            div()
                .text_size(px(12.5))
                .text_color(if detected_bulk > 0 {
                    theme.accent
                } else {
                    theme.text_secondary
                })
                .child(bulk_hint),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(div().flex_1().child(app.spotify_bulk_input.clone()))
                .child(primary_action_btn(
                    if busy {
                        "Importing..."
                    } else {
                        "Import to Liked"
                    },
                    theme,
                    |this, cx| this.submit_spotify_bulk_import(cx),
                    cx,
                )),
        );

    let file_card = div()
        .p(px(18.0))
        .rounded(px(14.0))
        .bg(theme.bg_card)
        .border_1()
        .border_color(theme.stroke)
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_primary)
                .child("Exportify CSV or Spotify GDPR JSON File"),
        )
        .child(
            div()
                .text_size(px(12.5))
                .text_color(theme.text_secondary)
                .child("Paste a local .csv, Playlist1.json, or YourLibrary.json path (Windows \"Copy as path\" quotes are handled automatically)."),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(div().flex_1().child(app.spotify_file_input.clone()))
                .child(secondary_action_btn(
                    if app.dialog_open {
                        "Opening..."
                    } else {
                        "Browse..."
                    },
                    theme,
                    |this, cx| this.browse_spotify_export_file(cx),
                    cx,
                ))
                .child(primary_action_btn(
                    if busy { "Importing..." } else { "Import File" },
                    theme,
                    |this, cx| this.submit_spotify_file_import(cx),
                    cx,
                )),
        );

    let profile_label = app
        .library
        .profile
        .as_ref()
        .map(|p| p.display_name.clone())
        .filter(|s| !s.is_empty());
    let conn_badge = if app.spotify_connected {
        match profile_label {
            Some(name) => format!("Connected · {name}"),
            None => "Connected".to_string(),
        }
    } else {
        "Not connected".to_string()
    };
    let last_sync = app
        .library
        .last_synced_at
        .as_deref()
        .unwrap_or("Never synced");

    let mut oauth_actions = div().flex().flex_wrap().items_center().gap(px(10.0));
    if app.spotify_connected {
        oauth_actions = oauth_actions
            .child(primary_action_btn(
                if busy { "Syncing..." } else { "Sync Library Now" },
                theme,
                |this, cx| this.sync_spotify_library(cx),
                cx,
            ))
            .child(secondary_action_btn(
                "Reconnect Spotify",
                theme,
                |this, cx| this.connect_spotify_oauth(cx),
                cx,
            ))
            .child(
                div()
                    .px(px(14.0))
                    .py(px(9.0))
                    .rounded_full()
                    .bg(theme.bg_elevated)
                    .border_1()
                    .border_color(theme.danger)
                    .text_color(theme.danger)
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .hover(move |s| s.bg(theme.danger).text_color(theme.accent_fg))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.disconnect_spotify(cx)),
                    )
                    .child("Disconnect"),
            );
    } else {
        oauth_actions = oauth_actions
            .child(primary_action_btn(
                if busy {
                    "Opening..."
                } else {
                    "Connect Spotify (PKCE)"
                },
                theme,
                |this, cx| this.connect_spotify_oauth(cx),
                cx,
            ))
            .child(secondary_action_btn(
                "Save Client ID",
                theme,
                |this, cx| this.save_spotify_client_id(cx),
                cx,
            ));
    }

    let oauth_card = div()
        .p(px(18.0))
        .rounded(px(14.0))
        .bg(theme.bg_card)
        .border_1()
        .border_color(theme.stroke)
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child("Spotify Account Sync (PKCE OAuth)"),
                )
                .child(
                    div()
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded_full()
                        .bg(if app.spotify_connected {
                            theme.accent_tint
                        } else {
                            theme.bg_elevated
                        })
                        .border_1()
                        .border_color(if app.spotify_connected {
                            theme.accent
                        } else {
                            theme.stroke
                        })
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if app.spotify_connected {
                            theme.accent
                        } else {
                            theme.text_muted
                        })
                        .child(conn_badge),
                ),
        )
        .child(
            div()
                .text_size(px(12.5))
                .text_color(theme.text_secondary)
                .child(format!(
                    "Last synced: {last_sync} · Library: {} playlists, {} liked songs.",
                    app.library.playlists.len(),
                    app.library.liked_tracks.len()
                )),
        )
        .child(
            div()
                .p(px(10.0))
                .rounded(px(10.0))
                .bg(theme.bg_elevated)
                .border_1()
                .border_color(theme.stroke)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.text_secondary)
                        .truncate()
                        .child(format!("Redirect URI: {}", app.state.redirect_uri)),
                )
                .child(secondary_action_btn(
                    "Copy URI",
                    theme,
                    |this, cx| this.copy_redirect_uri(cx),
                    cx,
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.text_secondary)
                        .child("Spotify App Client ID (add the Redirect URI above in your Spotify Developer Dashboard)"),
                )
                .child(app.spotify_client_id_input.clone()),
        )
        .child(oauth_actions);

    container
        .child(url_card)
        .child(bulk_card)
        .child(file_card)
        .child(oauth_card)
}

fn render_audio_and_tray_panel(app: &PulsePlayApp, cx: &mut Context<PulsePlayApp>) -> Div {
    let theme = app.theme;
    let yt_text = if app.yt_dlp_status.available {
        if app.yt_dlp_status.bundled {
            format!("Ready · built-in yt-dlp {}", app.yt_dlp_status.version)
        } else {
            format!("Ready · yt-dlp {}", app.yt_dlp_status.version)
        }
    } else {
        "yt-dlp not found — plays local music files & 30s previews".to_string()
    };

    let audio_panel = div()
        .p(px(18.0))
        .rounded(px(14.0))
        .bg(theme.bg_card)
        .border_1()
        .border_color(theme.stroke)
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child("Native Rust Audio Engine (rodio + InnerTube/yt-dlp)"),
                )
                .child(
                    div()
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded_full()
                        .bg(theme.bg_elevated)
                        .text_size(px(11.5))
                        .text_color(if app.yt_dlp_status.available {
                            theme.secondary
                        } else {
                            theme.text_muted
                        })
                        .child(yt_text),
                ),
        )
        .child(
            div()
                .text_size(px(12.5))
                .text_color(theme.text_secondary)
                .child(format!(
                    "Indexed local audio tracks: {} · Matches local files first before streaming.",
                    app.local_track_count
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(div().flex_1().child(app.local_dir_input.clone()))
                .child(secondary_action_btn(
                    if app.dialog_open {
                        "Opening..."
                    } else {
                        "Browse..."
                    },
                    theme,
                    |this, cx| this.browse_local_music_folder(cx),
                    cx,
                ))
                .child(primary_action_btn(
                    "Save & Scan Folder",
                    theme,
                    |this, cx| this.save_local_music_folder(cx),
                    cx,
                )),
        );

    let min_tray = app.settings.minimize_to_tray;
    let tray_panel = div()
        .p(px(18.0))
        .rounded(px(14.0))
        .bg(theme.bg_card)
        .border_1()
        .border_color(theme.stroke)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child("Minimize to Windows System Tray"),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(theme.text_secondary)
                        .child("Hides the desktop window to the tray when minimized so music keeps playing cleanly in the background. Relaunching PulsePlay restores the window."),
                ),
        )
        .child(
            div()
                .px(px(16.0))
                .py(px(9.0))
                .rounded_full()
                .flex_none()
                .bg(if min_tray {
                    theme.accent
                } else {
                    theme.bg_elevated
                })
                .border_1()
                .border_color(if min_tray { theme.accent } else { theme.stroke })
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if min_tray {
                    theme.accent_fg
                } else {
                    theme.text_secondary
                })
                .cursor_pointer()
                .hover(move |s| {
                    s.bg(if min_tray {
                        theme.accent_hover
                    } else {
                        theme.bg_hover
                    })
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| this.toggle_minimize_to_tray(cx)),
                )
                .child(if min_tray { "Enabled" } else { "Disabled" }),
        );

    let shortcut_items = [
        ("Space", "Play / Pause"),
        ("N / P", "Next / Previous track"),
        ("← / →", "Seek backward / forward 5s"),
        ("↑ / ↓", "Volume up / down 5%"),
        ("M", "Mute / Unmute"),
        ("S / R", "Shuffle / Repeat mode"),
        ("L", "Like / Unlike playing track"),
        ("F", "Toggle Full-Screen Pulse View"),
        ("Q", "Toggle Queue panel"),
        ("/ or Ctrl+K", "Focus Search"),
        ("Esc", "Close modal or Pulse View"),
        ("Media Keys", "Global Play, Next, Prev, Stop"),
    ];

    let mut shortcut_grid = div().flex().flex_wrap().gap(px(8.0));
    for (key, desc) in shortcut_items {
        shortcut_grid = shortcut_grid.child(
            div()
                .w(px(270.0))
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(10.0))
                .bg(theme.bg_elevated)
                .border_1()
                .border_color(theme.stroke)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.text_secondary)
                        .child(desc),
                )
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(2.0))
                        .rounded(px(6.0))
                        .bg(theme.bg_panel)
                        .border_1()
                        .border_color(theme.stroke_strong)
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child(key),
                ),
        );
    }

    let shortcuts_panel = div()
        .p(px(18.0))
        .rounded(px(14.0))
        .bg(theme.bg_card)
        .border_1()
        .border_color(theme.stroke)
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_primary)
                .child("Keyboard Shortcuts & Windows Media Keys"),
        )
        .child(
            div()
                .text_size(px(12.5))
                .text_color(theme.text_secondary)
                .child("Single-key shortcuts stay disabled while typing in search or form inputs. Hardware media keys and tray menu playback work even when minimized."),
        )
        .child(shortcut_grid);

    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .mt(px(14.0))
        .child(audio_panel)
        .child(tray_panel)
        .child(shortcuts_panel)
}

fn render_settings(app: &PulsePlayApp, cx: &mut Context<PulsePlayApp>) -> Div {
    let theme = app.theme;
    let tabs = [
        (SettingsTab::Themes, "Themes"),
        (SettingsTab::SpotifyImport, "Spotify Import"),
        (SettingsTab::AudioAndDesktop, "Audio & Tray"),
    ];

    let mut tab_bar = div().flex().flex_wrap().gap(px(8.0)).mt(px(16.0));
    for (tab, label) in tabs {
        let active = app.settings_tab == tab;
        let bg = if active {
            theme.accent
        } else {
            theme.bg_elevated
        };
        let fg = if active {
            theme.accent_fg
        } else {
            theme.text_secondary
        };
        let hover_bg = if active {
            theme.accent_hover
        } else {
            theme.bg_hover
        };
        tab_bar = tab_bar.child(
            div()
                .px(px(16.0))
                .py(px(7.0))
                .rounded_full()
                .bg(bg)
                .border_1()
                .border_color(if active { theme.accent } else { theme.stroke })
                .text_size(px(13.0))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(fg)
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.settings_tab = tab;
                        cx.notify();
                    }),
                )
                .child(label),
        );
    }

    let mut root = div()
        .flex()
        .flex_col()
        .w_full()
        .p(px(22.0))
        .child(
            div()
                .text_size(px(28.0))
                .font_weight(FontWeight::BOLD)
                .text_color(theme.text_primary)
                .child("Settings"),
        )
        .child(
            div()
                .mt(px(4.0))
                .text_size(px(13.0))
                .text_color(theme.text_secondary)
                .child("GPU-accelerated native UI · Themes, Spotify import, audio engine, and system tray."),
        )
        .child(tab_bar);

    match app.settings_tab {
        SettingsTab::Themes => {
            let themes = all_themes();
            let mut live_grid = div().flex().flex_wrap().gap(px(12.0));
            let mut static_grid = div().flex().flex_wrap().gap(px(12.0));
            for t in themes {
                let active = t.id == theme.id;
                let card = render_theme_card(t, active, theme, cx);
                if t.live {
                    live_grid = live_grid.child(card);
                } else {
                    static_grid = static_grid.child(card);
                }
            }
            root = root
                .child(section_header(
                    "Animated Live Themes",
                    Some("6 beat-reactive GPU scenes"),
                    theme,
                ))
                .child(live_grid)
                .child(section_header("Static Themes", Some("6 clean dark palettes"), theme))
                .child(static_grid);
        }
        SettingsTab::SpotifyImport => {
            root = root.child(render_spotify_import_panel(app, cx));
        }
        SettingsTab::AudioAndDesktop => {
            root = root.child(render_audio_and_tray_panel(app, cx));
        }
    }

    root
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::TopResult;

    #[test]
    fn test_showcase_matches_filter_respects_regions() {
        assert!(showcase_matches_filter(HomeFilter::All, "arab"));
        assert!(showcase_matches_filter(HomeFilter::Mixes, "global"));
        assert!(showcase_matches_filter(HomeFilter::Arab, "arab"));
        assert!(showcase_matches_filter(HomeFilter::Arab, "all"));
        assert!(!showcase_matches_filter(HomeFilter::Arab, "global"));
        assert!(showcase_matches_filter(HomeFilter::Global, "global"));
        assert!(!showcase_matches_filter(HomeFilter::Global, "arab"));
        assert!(!showcase_matches_filter(HomeFilter::Stations, "all"));
    }

    #[test]
    fn test_extract_top_result_handles_artist_and_track_and_fallback() {
        let artist = Artist {
            id: "27".to_string(),
            name: "Daft Punk".to_string(),
            image: "https://e-cdns-images.dzcdn.net/images/artist/abc/500x500.jpg".to_string(),
            fans: 4_200_000,
            album_count: 18,
        };
        let track = Track {
            id: "dz_1".to_string(),
            title: "Get Lucky".to_string(),
            artist: "Daft Punk".to_string(),
            ..Track::default()
        };

        let artist_resp = SearchResponse {
            source: "catalog".to_string(),
            top_result: Some(TopResult {
                kind: "artist".to_string(),
                item: serde_json::to_value(&artist).unwrap(),
            }),
            tracks: vec![track.clone()],
            artists: vec![artist.clone()],
            albums: Vec::new(),
        };
        match extract_top_result(&artist_resp) {
            Some(SearchTopResult::Artist(a)) => {
                assert_eq!(a.id, "27");
                assert_eq!(a.name, "Daft Punk");
            }
            other => panic!("expected artist top result, got {other:?}"),
        }

        let track_resp = SearchResponse {
            source: "catalog".to_string(),
            top_result: Some(TopResult {
                kind: "track".to_string(),
                item: serde_json::to_value(&track).unwrap(),
            }),
            tracks: vec![track.clone()],
            artists: vec![artist],
            albums: Vec::new(),
        };
        match extract_top_result(&track_resp) {
            Some(SearchTopResult::Track(t)) => assert_eq!(t.title, "Get Lucky"),
            other => panic!("expected track top result, got {other:?}"),
        }

        let fallback_resp = SearchResponse {
            source: "catalog".to_string(),
            top_result: None,
            tracks: vec![track],
            artists: Vec::new(),
            albums: Vec::new(),
        };
        assert!(matches!(
            extract_top_result(&fallback_resp),
            Some(SearchTopResult::Track(_))
        ));
    }
}
