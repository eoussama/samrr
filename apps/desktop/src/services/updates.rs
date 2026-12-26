//! Whether there is a newer Samrr, which is asked once a day.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui_kit::{App, Context, Global, Window};
use samrr_updates::{is_newer, newer_than};

use super::settings::Settings;

/// The version of this Samrr.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How long an answer holds.
const A_WHILE: Duration = Duration::from_hours(24);

/// Where the releases are listed, or nothing where nobody is to ask.
pub(crate) struct Updates(Option<String>);

impl Global for Updates {}

impl Updates {
    /// Ask for the releases at an address, or never.
    pub(crate) fn init(releases: Option<String>, cx: &mut App) {
        cx.set_global(Self(releases));
    }

    /// The newer version there is, as far as is known.
    pub(crate) fn newer(cx: &App) -> Option<&str> {
        Settings::get(cx)
            .newest
            .as_deref()
            .filter(|version| is_newer(version, VERSION))
    }

    /// Ask whether there is a newer version, when the player lets Samrr ask and it has not today.
    /// `tell` is for when there is. Without an answer nothing is said, and it is asked again the
    /// next time Samrr opens.
    pub(crate) fn look<V: 'static>(
        tell: impl FnOnce(&mut V, &mut Window, &mut Context<V>) + 'static,
        window: &Window,
        cx: &mut Context<V>,
    ) {
        let settings = Settings::get(cx);
        let releases = cx.global::<Self>().0.clone();

        let Some(releases) =
            releases.filter(|_| settings.updates && is_due(settings.asked_at, now()))
        else {
            return;
        };

        cx.spawn_in(window, async move |this, cx| {
            let answer = blocking::unblock(move || newer_than(VERSION, &releases)).await;

            // Once the window is gone, there is nobody to tell.
            let _ = this.update_in(cx, |this, window, cx| {
                let Ok(newest) = answer else {
                    return;
                };
                let is_there = newest.is_some();

                Settings::update(cx, |settings| {
                    settings.asked_at = now();
                    settings.newest = newest;
                });

                if is_there {
                    tell(this, window, cx);
                }
            });
        })
        .detach();
    }
}

/// Whether it is time to ask again. A clock that was put back would otherwise put it off for as
/// long as it was wrong.
fn is_due(asked_at: u64, now: u64) -> bool {
    now < asked_at || now - asked_at >= A_WHILE.as_secs()
}

/// The time in seconds since 1970.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_asked_once_a_day() {
        let day = A_WHILE.as_secs();

        assert!(is_due(0, 1_800_000_000));
        assert!(!is_due(1_800_000_000, 1_800_000_000 + day - 1));
        assert!(is_due(1_800_000_000, 1_800_000_000 + day));

        // It was asked at a time that has not come yet.
        assert!(is_due(1_900_000_000, 1_800_000_000));
        assert!(now() > 1_700_000_000);
    }
}
