//! Where everything Samrr saves is, and moving it.

use gpui_kit::{App, AppContext as _, Context, Entity, Global};
use samrr_storage::{Homes, Place, Storage, StorageError};

use super::image_cache::DecodedPictures;
use super::pictures::Pictures;
use super::record::Record;
use super::settings::Settings;
use crate::helpers::storage_error_text;
use crate::language::say;

/// Where everything Samrr saves is. A view that shows it observes this.
pub struct Files {
    storage: Storage,

    /// Whether everything is being moved.
    moving: bool,

    /// Why the last move did not happen, when it did not.
    error: Option<StorageError>,
}

/// The files the whole app shares.
struct GlobalFiles(Entity<Files>);

impl Global for GlobalFiles {}

impl Files {
    /// Find the place the player chose, and take the settings and the pictures from it.
    pub(crate) fn init(homes: Homes, downloads: bool, cx: &mut App) {
        let storage = Storage::open(homes);

        Settings::load(storage.settings(), cx);
        Record::keep_in(storage.history(), cx);
        Pictures::init(storage.pictures(), downloads, cx);
        DecodedPictures::init(cx);

        let files = cx.new(|_| Self {
            storage,
            moving: false,
            error: None,
        });
        cx.set_global(GlobalFiles(files));
    }

    /// The files the whole app shares.
    #[must_use]
    pub fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalFiles>().0.clone()
    }

    /// Where they are.
    #[must_use]
    pub fn storage(&self) -> &Storage {
        &self.storage
    }

    /// Whether they are being moved.
    #[must_use]
    pub fn is_moving(&self) -> bool {
        self.moving
    }

    /// Why the last move did not happen, when it did not.
    #[must_use]
    pub fn error(&self) -> Option<&StorageError> {
        self.error.as_ref()
    }

    /// The same in words.
    pub(crate) fn error_text(&self) -> Option<String> {
        let why = storage_error_text(self.error()?);

        Some(format!("{} {why}", say("settings.not_moved")))
    }

    /// What stands in the way of where everything should be, and that it is somewhere else, or
    /// nothing when it is there.
    pub(crate) fn problem_text(&self) -> Option<String> {
        let why = storage_error_text(self.storage.problem()?);

        Some(format!("{why} {}", say("settings.fallback")))
    }

    /// Move everything to another place, on a thread that may wait.
    ///
    /// It goes on when whoever asked for it is gone, as half of a move is worse than either
    /// end of it. Until it is done, nothing is saved and no picture downloaded.
    pub(crate) fn move_to(&mut self, place: Place, cx: &mut Context<Self>) {
        if self.moving {
            return;
        }

        self.moving = true;
        self.error = None;
        cx.notify();

        Settings::hold(cx);
        Record::hold(cx);
        let queue = Pictures::global(cx).update(cx, |pictures, _| pictures.pause());
        let storage = self.storage.clone();

        cx.spawn(async move |this, cx| {
            let moved = blocking::unblock(move || {
                if let Some(queue) = queue {
                    queue.close();
                }

                storage.move_to(place)
            })
            .await;

            // The app is closing when this is gone, and with it everything there is to resume.
            let _ = this.update(cx, |this, cx| {
                this.moving = false;

                match moved {
                    Ok(storage) => this.storage = storage,
                    Err(error) => this.error = Some(error),
                }

                let storage = this.storage.clone();
                Settings::keep_in(storage.settings(), cx);
                Record::keep_in(storage.history(), cx);
                Pictures::global(cx).update(cx, |it, cx| it.open(storage.pictures(), cx));
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use gpui_kit::TestAppContext;
    use tempfile::tempdir;

    use super::*;

    #[gpui_kit::test]
    fn one_move_is_finished_before_another(cx: &mut TestAppContext) {
        cx.executor().allow_parking();
        let computer = tempdir().unwrap();
        let homes = Homes {
            program: Some(computer.path().join("app")),
            config: Some(computer.path().join("config")),
            cache: Some(computer.path().join("cache")),
        };
        std::fs::create_dir(computer.path().join("app")).unwrap();

        // Pictures are downloaded, so the queue has to end before anything moves.
        cx.update(|cx| Files::init(homes, true, cx));
        let files = cx.update(|cx| Files::global(cx));

        files.update(cx, |files, cx| {
            files.move_to(Place::Profile, cx);
            files.move_to(Place::Folder(computer.path().to_owned()), cx);
            assert!(files.is_moving());
        });

        let started = Instant::now();
        while files.read_with(cx, |files, _| files.is_moving()) {
            assert!(started.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(5));
            cx.run_until_parked();
        }

        files.read_with(cx, |files, _| {
            assert_eq!(*files.storage().place(), Place::Profile);
            assert_eq!(files.error(), None);
        });
    }
}
