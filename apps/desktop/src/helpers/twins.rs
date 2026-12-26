//! Showing what tells an app from another of the same name.

use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::prelude::*;
use gpui_kit::{Div, px};
use samrr_library::{App, Difference, System};

use crate::language::{h_flex, say_with};

/// The marks of the systems an app is for, or its number, for one that shares its name with
/// another. They go beside the name.
pub(crate) fn difference_mark(app: &App, cx: &gpui_kit::App) -> Option<Div> {
    let mark = h_flex()
        .flex_none()
        .gap_1()
        .text_xs()
        .text_color(cx.theme().muted_foreground);

    Some(match app.told_apart_by.as_ref()? {
        Difference::Systems(systems) => mark.children(systems.iter().map(|system| {
            Icon::empty()
                .data(mark_of(*system))
                .size(px(13.))
                .text_color(cx.theme().muted_foreground)
        })),
        Difference::Number => mark.child(app.id.to_string()),
    })
}

/// The same in words, for whoever does not know a mark.
pub(crate) fn difference_text(app: &App) -> Option<String> {
    Some(match app.told_apart_by.as_ref()? {
        Difference::Systems(systems) => {
            let names = systems.iter().map(|system| system.name().to_owned());
            let names = names
                .reduce(|one, other| say_with("list.and", &[("one", &one), ("other", &other)]));

            say_with("twin.systems", &[("systems", &names.unwrap_or_default())])
        }
        Difference::Number => say_with("twin.number", &[("number", &app.id)]),
    })
}

/// The mark a system is known by. Those of a Mac and of Linux are from Simple Icons, which gives
/// them to everyone.
fn mark_of(system: System) -> &'static [u8] {
    match system {
        System::Windows => include_bytes!("../../assets/systems/windows.svg"),
        System::Mac => include_bytes!("../../assets/systems/mac.svg"),
        System::Linux => include_bytes!("../../assets/systems/linux.svg"),
    }
}

#[cfg(test)]
mod tests {
    use samrr_library::{Activity, App, AppKind, Artwork, Difference, System};

    use super::{difference_text, mark_of};

    #[test]
    fn every_system_has_a_mark_of_its_own() {
        let marks = [System::Windows, System::Mac, System::Linux].map(mark_of);

        assert!(marks.iter().all(|mark| mark.starts_with(b"<svg")));
        assert!(marks[0] != marks[1] && marks[1] != marks[2] && marks[0] != marks[2]);
    }

    #[test]
    fn says_what_a_mark_means() {
        let said = |told_apart_by| {
            difference_text(&App {
                id: 7,
                name: "Harbor".to_owned(),
                kind: AppKind::Game,
                artwork: Artwork::Url(String::new()),
                manageable: true,
                activity: Activity::default(),
                told_apart_by,
            })
        };

        assert_eq!(said(None), None);
        assert_eq!(
            said(Some(Difference::Systems(vec![System::Mac]))).unwrap(),
            "The version for Mac",
        );
        assert_eq!(
            said(Some(Difference::Systems(vec![
                System::Windows,
                System::Linux
            ])))
            .unwrap(),
            "The version for Windows and Linux",
        );
        assert_eq!(
            said(Some(Difference::Number)).unwrap(),
            "App 7, one of several with this name",
        );
    }
}
