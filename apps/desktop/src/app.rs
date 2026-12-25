//! Starting Samrr.

use std::env;
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::TitleBar;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Bounds, Entity, Task, WindowBounds, WindowDecorations, WindowOptions, px,
    size,
};

use crate::actions::bind_keys;
use crate::services::{Connector, Icons, Pictures, Settings, apply_appearance, load_theme};
use crate::views::MainView;

/// The name the system knows the window by, which ties it to its icon and its launcher.
const APP_ID: &str = "es.ouss.samrr";

/// What Samrr is started with.
#[derive(Default)]
pub struct Setup {
    /// How agents are started.
    pub connector: Connector,

    /// The file the settings are kept in, or `None` to forget them.
    pub settings: Option<PathBuf>,

    /// The folder pictures are downloaded into, or `None` to show only those Steam keeps on
    /// this computer.
    pub pictures: Option<PathBuf>,
}

/// Open the window, and return once it is closed.
pub fn run() {
    gpui_kit::application().with_assets(Icons).run(|cx| {
        setup(
            Setup {
                settings: dirs::config_dir().map(|folder| folder.join("samrr/settings.json")),
                pictures: Some(
                    dirs::cache_dir()
                        .unwrap_or_else(env::temp_dir)
                        .join("samrr/pictures"),
                ),
                ..Setup::default()
            },
            cx,
        );

        open_main_window(cx).detach_and_log_err(cx);
        cx.activate(true);
    });
}

/// Prepare everything the window needs.
pub fn setup(setup: Setup, cx: &mut App) {
    gpui_kit::init(cx);
    load_theme(cx);
    bind_keys(cx);

    Settings::load(setup.settings, cx);
    Pictures::init(setup.pictures, cx);
    cx.set_global(setup.connector);

    // Samrr is its window. On a Mac an app would otherwise stay open without one.
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
}

/// Open the window.
pub fn open_main_window(
    cx: &mut App,
) -> Task<gpui_kit::Result<(AnyWindowHandle, Entity<MainView>)>> {
    let bounds = Bounds::centered(None, size(px(1120.), px(740.)), cx);
    let icon = image::load_from_memory(include_bytes!("../../../assets/icons/256x256.png"));

    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(820.), px(520.))),
        // The window has a title bar of its own, and one is enough.
        window_decorations: Some(WindowDecorations::Client),
        app_id: Some(APP_ID.to_owned()),
        icon: icon.ok().map(|icon| Arc::new(icon.into_rgba8())),
        ..TitleBar::window_options()
    };

    gpui_kit::open_window(options, cx, |window, cx| {
        window.set_window_title("Samrr");
        apply_appearance(window, cx);

        cx.new(|cx| MainView::new(window, cx))
    })
}
