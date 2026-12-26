//! Starting Samrr.

use std::env;
use std::ffi::OsString;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui_kit::component::TitleBar;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Bounds, Entity, Task, TitlebarOptions, WindowBounds, WindowDecorations,
    WindowOptions, point, px, size,
};

use samrr_storage::Homes;
use samrr_updates::RELEASES;

use crate::actions::bind_keys;
use crate::services::{
    Connector, Files, Icons, Updates, apply_appearance, init_language, load_theme,
};
use crate::views::{BAR_HEIGHT, MainView};

/// The name the system knows the window by, which ties it to its icon and its launcher.
const APP_ID: &str = "es.ouss.samrr";

/// Lets the window open where there is no screen, for the tests, when it is set.
const NO_SCREEN_ENV: &str = "SAMRR_NO_SCREEN";

/// What Samrr is started with.
pub struct Setup {
    /// How agents are started.
    pub connector: Connector,

    /// The folders the places Samrr can keep its files in are found from.
    pub homes: Homes,

    /// Whether pictures are downloaded, rather than only those shown that Steam keeps on this
    /// computer.
    pub downloads: bool,

    /// The language of the system, by the name it gives it, or nothing when it does not say.
    pub language: Option<String>,

    /// Where the releases of Samrr are listed, to look for a newer one, or nothing to never look.
    pub releases: Option<String>,
}

impl Default for Setup {
    /// What it is started with by a player.
    fn default() -> Self {
        Self {
            connector: Connector::default(),
            homes: Homes::of_this_program(),
            downloads: true,
            language: sys_locale::get_locale(),
            releases: Some(RELEASES.to_owned()),
        }
    }
}

/// Open the window, and return once it is closed, with whether it was ever open.
pub fn run() -> ExitCode {
    if !has_screen(|name| env::var_os(name)) && env::var_os(NO_SCREEN_ENV).is_none() {
        eprintln!("there is no screen to open the window on");

        return ExitCode::FAILURE;
    }

    let failed = Arc::new(AtomicBool::new(false));
    let fails = failed.clone();

    gpui_kit::application().with_assets(Icons).run(|cx| {
        setup(Setup::default(), cx);

        let opening = open_main_window(cx);
        cx.spawn(async move |cx| {
            let opened = opening.await;
            cx.update(|cx| quit_without_window(opened, &fails, cx));
        })
        .detach();
        cx.activate(true);
    });

    ExitCode::from(u8::from(failed.load(Ordering::Relaxed)))
}

/// Whether there is anything to show a window on, as `variable` says what the environment holds.
/// Where there is not, one could be opened all the same, for nobody to see.
fn has_screen(variable: impl Fn(&str) -> Option<OsString>) -> bool {
    let is_set = |name| variable(name).is_some_and(|value| !value.is_empty());

    !cfg!(target_os = "linux") || is_set("DISPLAY") || is_set("WAYLAND_DISPLAY")
}

/// Quit when the window could not be opened, and say why. Without its window Samrr would go on
/// with nothing to show for it.
fn quit_without_window<T>(opened: gpui_kit::Result<T>, failed: &AtomicBool, cx: &mut App) {
    if let Err(error) = opened {
        eprintln!("the window could not be opened: {error:#}");
        failed.store(true, Ordering::Relaxed);
        cx.quit();
    }
}

/// Prepare everything the window needs.
pub fn setup(setup: Setup, cx: &mut App) {
    gpui_kit::init(cx);
    load_theme(cx);
    bind_keys(cx);

    Files::init(setup.homes, setup.downloads, cx);
    init_language(setup.language.as_deref(), cx);
    Updates::init(setup.releases, cx);
    cx.set_global(setup.connector);

    // Samrr is its window. On a Mac an app would otherwise stay open without one.
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
}

/// How the window is opened: in the middle of the screen, with a bar of its own.
fn window_options(cx: &App) -> WindowOptions {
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
    let above = (BAR_HEIGHT - px(14.)) / 2.;
    options.titlebar = options.titlebar.map(|bar| TitlebarOptions {
        traffic_light_position: Some(point(px(12.), above)),
        ..bar
    });

    options
}

/// Open the window.
pub fn open_main_window(
    cx: &mut App,
) -> Task<gpui_kit::Result<(AnyWindowHandle, Entity<MainView>)>> {
    gpui_kit::open_window(window_options(cx), cx, |window, cx| {
        window.set_window_title("Samrr");
        apply_appearance(window, cx);

        cx.new(|cx| MainView::new(window, cx))
    })
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::*;

    #[test]
    fn there_is_a_screen_where_the_system_names_one() {
        let has = |set: &[(&str, &str)]| {
            has_screen(|name| {
                let (_, value) = set.iter().find(|(set, _)| *set == name)?;

                Some(OsString::from(value))
            })
        };

        assert!(has(&[("DISPLAY", ":0")]));
        assert!(has(&[("WAYLAND_DISPLAY", "wayland-0")]));

        // The others always have one.
        let without = !cfg!(target_os = "linux");
        assert_eq!(has(&[]), without);
        assert_eq!(has(&[("DISPLAY", "")]), without);
    }

    #[gpui_kit::test]
    fn the_window_opens_large_enough_and_with_its_icon(cx: &mut TestAppContext) {
        let options = cx.update(|cx| window_options(cx));

        let bounds = options.window_bounds.unwrap().get_bounds();
        assert_eq!(bounds.size, size(px(1180.), px(760.)));
        assert_eq!(options.window_min_size, Some(size(px(900.), px(540.))));
        assert_eq!(options.app_id.as_deref(), Some(APP_ID));

        // It has a bar of its own, with the buttons of a Mac in the middle of its height.
        assert_eq!(options.window_decorations, Some(WindowDecorations::Client));
        assert_eq!(
            options.titlebar.unwrap().traffic_light_position,
            Some(point(px(12.), px(16.)))
        );
        assert_eq!(options.icon.unwrap().dimensions(), (256, 256));
    }

    #[gpui_kit::test]
    fn a_window_that_does_not_open_is_a_failure(cx: &mut TestAppContext) {
        let failed = AtomicBool::new(false);

        cx.update(|cx| quit_without_window(Ok(()), &failed, cx));
        assert!(!failed.load(Ordering::Relaxed));

        let error = std::io::Error::other("there is no graphics card");
        cx.update(|cx| quit_without_window::<()>(Err(error.into()), &failed, cx));
        assert!(failed.load(Ordering::Relaxed));
    }
}
