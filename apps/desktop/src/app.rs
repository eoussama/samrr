//! Starting Samrr.

use std::sync::Arc;

use gpui_kit::component::TitleBar;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Bounds, Entity, Task, WindowBounds, WindowDecorations, WindowOptions,
    point, px, size,
};

use samrr_storage::Homes;

use crate::actions::{bind_keys, fill_menu_bar};
use crate::services::{Connector, Files, Icons, apply_appearance, load_theme};
use crate::views::{BAR_HEIGHT, MainView};

/// The name the system knows the window by, which ties it to its icon and its launcher.
const APP_ID: &str = "es.ouss.samrr";

/// What Samrr is started with.
pub struct Setup {
    /// How agents are started.
    pub connector: Connector,

    /// The folders the places Samrr can keep its files in are found from.
    pub homes: Homes,

    /// Whether pictures are downloaded, rather than only those shown that Steam keeps on this
    /// computer.
    pub downloads: bool,
}

impl Default for Setup {
    /// What it is started with by a player.
    fn default() -> Self {
        Self {
            connector: Connector::default(),
            homes: Homes::of_this_program(),
            downloads: true,
        }
    }
}

/// Open the window, and return once it is closed.
pub fn run() {
    gpui_kit::application().with_assets(Icons).run(|cx| {
        setup(Setup::default(), cx);

        let opening = open_main_window(cx);
        cx.spawn(async move |cx| {
            // Without its window Samrr would go on with nothing to show for it.
            if let Err(error) = opening.await {
                eprintln!("the window could not be opened: {error:#}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}

/// Prepare everything the window needs.
pub fn setup(setup: Setup, cx: &mut App) {
    gpui_kit::init(cx);
    load_theme(cx);
    bind_keys(cx);
    fill_menu_bar(cx);

    Files::init(setup.homes, setup.downloads, cx);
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
    let bounds = Bounds::centered(None, size(px(1180.), px(760.)), cx);
    let icon = image::load_from_memory(include_bytes!("../../../assets/icons/256x256.png"));

    let mut options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(900.), px(540.))),
        // The window has a title bar of its own, and one is enough.
        window_decorations: Some(WindowDecorations::Client),
        app_id: Some(APP_ID.to_owned()),
        icon: icon.ok().map(|icon| Arc::new(icon.into_rgba8())),
        ..TitleBar::window_options()
    };

    // A Mac draws its own buttons over the bar, which is higher than the one they are made for.
    if let Some(bar) = &mut options.titlebar {
        let above = (BAR_HEIGHT - px(14.)) / 2.;
        bar.traffic_light_position = Some(point(px(12.), above));
    }

    gpui_kit::open_window(options, cx, |window, cx| {
        window.set_window_title("Samrr");
        apply_appearance(window, cx);

        cx.new(|cx| MainView::new(window, cx))
    })
}
