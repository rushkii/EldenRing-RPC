use std::{env, process};

use elden_watch::{
    gui::{
        fonts::register_bundled_fonts,
        settings::{load_settings, settings_path},
        theme::{apply_dark_theme, apply_fonts},
        workspace::{bind_workspace_keys, Workspace, WorkspacePaths},
    },
    save_locator::default_save_root,
};
use gpui_kit::{
    component::TitleBar,
    gpui::{px, size, App, AppContext as _, Bounds, WindowBounds, WindowOptions},
};

const DEFAULT_WINDOW_SIZE: (f32, f32) = (1280., 820.);
const MINIMUM_WINDOW_SIZE: (f32, f32) = (960., 640.);

fn main() {
    let settings_path = env::var_os("APPDATA").map(|appdata| settings_path(appdata.as_ref()));
    let paths = WorkspacePaths {
        settings_path: settings_path.clone(),
        save_root: default_save_root().ok(),
        temp_root: env::temp_dir(),
    };
    let settings = settings_path
        .as_deref()
        .map(load_settings)
        .unwrap_or_default();

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            apply_dark_theme(cx);
            register_bundled_fonts(cx);
            apply_fonts(&settings.fonts, cx);
            bind_workspace_keys(cx);
            let bounds = Bounds::centered(
                None,
                size(px(DEFAULT_WINDOW_SIZE.0), px(DEFAULT_WINDOW_SIZE.1)),
                cx,
            );
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(MINIMUM_WINDOW_SIZE.0), px(MINIMUM_WINDOW_SIZE.1))),
                ..TitleBar::window_options()
            };
            let opened = gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| Workspace::new(settings, paths, window, cx))
            });
            if let Err(error) = opened {
                eprintln!("error: could not open the main window: {error}");
                process::exit(1);
            }
            cx.on_window_closed(|cx, _| cx.quit()).detach();
        });
}
