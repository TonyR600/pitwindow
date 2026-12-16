//! PitWindow – Desktop-Programm zum Einrichten der Passthrough-Masken.

#![windows_subsystem = "windows"]

mod gui;

use gpui_kit::component::{Theme, ThemeMode, TitleBar};
use gpui_kit::*;

fn main() {
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(move |cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        gui::apply_theme(cx);

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1320.0), px(860.0)), cx))),
            window_min_size: Some(size(px(1040.0), px(680.0))),
            app_id: Some("PitWindow".into()),
            ..TitleBar::window_options()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            window.set_window_title("PitWindow");
            cx.new(|cx| gui::PitApp::new(window, cx))
        })
        .detach_and_log_err(cx);
    });
}
