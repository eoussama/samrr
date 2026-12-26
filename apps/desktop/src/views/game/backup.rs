//! Files of where the player stands with the game: a backup, the way back there, and a table.

use std::fmt::Display;
use std::path::Path;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::NotificationType;
use gpui_kit::{Context, PathPromptOptions, Window};
use samrr_backup::{Backup, Restored};
use samrr_export::table;
use samrr_storage::write_whole;

use super::view::GameView;
use crate::helpers::{backup_error_text, date, day_of_today, documents, file_name, now, passing};
use crate::language::{say, say_number, say_with};

/// What is said when the system has no way to ask for a file.
fn no_picker(error: &impl Display) -> String {
    say_with("file.no_picker", &[("error", error)])
}

impl GameView {
    /// Ask for a file, and keep where the player stands in Steam in it. What is still to be stored
    /// is not part of that.
    pub(super) fn back_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.editor else {
            return;
        };

        let backup = Backup::new(self.app.id, &self.app.name, editor.game(), now());
        let name = file_name(
            &self.app.name,
            &format!("{} {}", say("backup.word"), day_of_today()),
            "json",
        );

        Self::save_as(
            &name,
            move |path| backup.save(path),
            backup_error_text,
            window,
            cx,
        );
    }

    /// Ask for a file, and write the achievements and the statistics to it as a table, as they are
    /// in Steam.
    pub(super) fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.editor else {
            return;
        };

        let table = table(editor.game());
        let name = file_name(&self.app.name, &day_of_today(), "csv");

        Self::save_as(
            &name,
            move |path| write_whole(path, table.as_bytes()),
            |error| say_with("file.table_not_saved", &[("error", error)]),
            window,
            cx,
        );
    }

    /// Ask where to save something as a file, have `write` do it on a thread that may wait, and say
    /// what came of it. `why` puts into words that it was not.
    pub(super) fn save_as<E: Send + 'static>(
        name: &str,
        write: impl FnOnce(&Path) -> Result<(), E> + Send + 'static,
        why: impl FnOnce(&E) -> String + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chosen = cx.prompt_for_new_path(&documents(), Some(name));

        cx.spawn_in(window, async move |this, cx| {
            // A window that is closed answers nothing, as does one that is told never mind.
            let saved = match chosen.await.unwrap_or(Ok(None)) {
                Ok(None) => return,
                Ok(Some(path)) => blocking::unblock(move || write(&path).map(|()| path))
                    .await
                    .map_err(|error| why(&error)),
                Err(error) => Err(no_picker(&error)),
            };

            // Once the game is closed, there is nobody to tell.
            let _ = this.update_in(cx, |_, window, cx| {
                window.push_notification(
                    match saved {
                        Ok(path) => passing(
                            NotificationType::Success,
                            say_with("file.saved", &[("file", &path.display())]),
                        ),
                        Err(error) => passing(NotificationType::Error, error),
                    },
                    cx,
                );
            });
        })
        .detach();
    }

    /// Ask for a backup, and change the game to where the player stood then, for it to be stored.
    pub(super) fn restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app_id = self.app.id;
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(say("backup.restore").into()),
        });

        cx.spawn_in(window, async move |this, cx| {
            let chosen = chosen.await.unwrap_or(Ok(None));
            let backup = match chosen.map(|paths| paths.and_then(|paths| paths.into_iter().next()))
            {
                Ok(None) => return,
                Ok(Some(path)) => blocking::unblock(move || Backup::open(&path, app_id))
                    .await
                    .map_err(|error| backup_error_text(&error)),
                Err(error) => Err(no_picker(&error)),
            };

            // Once the game is closed, there is nothing to change.
            let _ = this.update_in(cx, |this, window, cx| {
                let said = backup.and_then(|backup| this.go_back_to(&backup, cx));

                window.push_notification(
                    match said {
                        Ok(text) => passing(NotificationType::Info, text),
                        Err(error) => passing(NotificationType::Error, error),
                    },
                    cx,
                );
            });
        })
        .detach();
    }

    /// Change the game to where the player stood when a backup was made, and tell what came of it.
    fn go_back_to(&mut self, backup: &Backup, cx: &mut Context<Self>) -> Result<String, String> {
        // It may have been reloaded or stored while the file was chosen.
        let Some(editor) = self.editor.as_mut().filter(|_| self.task.is_none()) else {
            return Err(say("backup.busy").to_owned());
        };

        let restored = backup.restore(editor);

        self.fields.clear();
        self.selected.clear();
        self.stored = None;
        self.refresh(cx);

        Ok(restored_text(restored, &date(backup.saved_at)))
    }
}

/// What came of going back to where the player stood on a day.
fn restored_text(restored: Restored, day: &str) -> String {
    let Restored { changed, left_out } = restored;

    let date: &dyn Display = &day;

    match (changed, left_out) {
        (0, 0) => say_with("backup.same", &[("date", date)]),
        (0, _) => say_with("backup.nothing", &[("date", date)]),
        _ => {
            let changes = say_number("backup.changes", changed, &[("date", date)]);

            if left_out == 0 {
                changes
            } else {
                format!("{changes} {}", say_number("backup.rest", left_out, &[]))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_came_of_going_back() {
        let text = |changed, left_out| restored_text(Restored { changed, left_out }, "1 Jan 2026");

        assert_eq!(text(0, 0), "You stand where you stood on 1 Jan 2026.");
        assert_eq!(
            text(1, 0),
            "1 change to store, to be back where you stood on 1 Jan 2026.",
        );
        assert_eq!(
            text(3, 2),
            "3 changes to store, to be back where you stood on 1 Jan 2026. \
             2 other things cannot go back.",
        );
        assert_eq!(
            text(0, 2),
            "Nothing can go back to where it was on 1 Jan 2026."
        );
    }
}
