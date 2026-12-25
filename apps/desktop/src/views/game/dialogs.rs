//! What is asked before something is lost. Nothing else interrupts the player.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::prelude::*;
use gpui_kit::{Context, SharedString, Window};
use samrr_core::Editor;

use super::view::{GameView, Task};
use crate::helpers::{Question, answers, count, date};

impl GameView {
    /// Store the changes, when there are any. Locking an achievement loses the day it was
    /// unlocked, so that is asked about first.
    pub(crate) fn store(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_store() {
            return;
        }

        let Some(editor) = self.editor.as_ref().filter(|it| it.lock_count() > 0) else {
            self.start(Task::Store, window, cx);
            return;
        };

        let question = Question {
            title: format!(
                "Store {} in {}?",
                count(editor.change_count(), "change", "changes"),
                self.app.name,
            ),
            explanation: loss_text(editor),
            never_mind: "Cancel",
            answer: format!(
                "Store and lose {}",
                count(editor.lock_count(), "date", "dates")
            ),
        };

        question.ask(
            |this: &mut Self, window, cx| this.start(Task::Store, window, cx),
            window,
            cx,
        );
    }

    /// How much is lost when the changes go, in words.
    fn unstored_text(&self) -> String {
        format!(
            "{} not stored in Steam yet.",
            count(self.change_count(), "change is", "changes are")
        )
    }

    /// What is asked before the game is left with its changes.
    pub(crate) fn leaving(&self) -> Question {
        let name = &self.app.name;

        // What Steam was asked to store is stored whether anyone waits for it or not.
        if self.task == Some(Task::Store) {
            return Question {
                title: format!("Leave {name} while Steam stores?"),
                explanation: format!(
                    "{} on the way to Steam, which can no longer be taken back.",
                    count(self.change_count(), "change is", "changes are"),
                ),
                never_mind: "Stay",
                answer: "Leave".to_owned(),
            };
        }

        Question {
            title: format!("Leave {name} without storing?"),
            explanation: self.unstored_text(),
            never_mind: "Keep editing",
            answer: "Discard changes".to_owned(),
        }
    }

    /// Ask Steam again where the player stands, unless it is still asked for something. What was
    /// changed goes, so ask first.
    pub(crate) fn ask_to_reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.change_count() == 0 || self.is_busy() {
            self.start(Task::Load, window, cx);
            return;
        }

        let question = Question {
            title: "Discard changes and reload?".to_owned(),
            explanation: self.unstored_text(),
            never_mind: "Cancel",
            answer: "Discard and reload".to_owned(),
        };

        // They go once Steam said where the player stands, and stay when it does not.
        question.ask(
            |this: &mut Self, window, cx| this.start(Task::Load, window, cx),
            window,
            cx,
        );
    }

    /// Set the statistics back to where they started, and lock the achievements when that is
    /// ticked. Neither can be undone, so ask first.
    pub(super) fn ask_to_reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = SharedString::from(format!("Reset {}?", self.app.name));
        let explanation = SharedString::from(reset_text(self.change_count()));
        let this = cx.weak_entity();
        let ticked = cx.new(|_| false);

        window.open_alert_dialog(cx, move |alert, _, cx| {
            let this = this.clone();
            let achievements_too = *ticked.read(cx);
            let ticking = ticked.clone();

            alert
                .title(title.clone())
                .description(explanation.clone())
                .child(
                    Checkbox::new("reset-achievements")
                        .label(
                            "Also lock every achievement, which loses the dates they were unlocked",
                        )
                        .checked(achievements_too)
                        .cursor_pointer()
                        .on_change(move |on, window, cx| {
                            ticking.update(cx, |ticked, _| *ticked = *on);
                            window.refresh();
                        }),
                )
                .footer(answers(
                    "Cancel",
                    if achievements_too {
                        "Reset and lock all"
                    } else {
                        "Reset statistics"
                    },
                ))
                .on_ok(move |_, window, cx| {
                    // Once the game is closed, there is nothing left to do it to.
                    let _ = this.update(cx, |this, cx| {
                        this.start(Task::Reset { achievements_too }, window, cx);
                    });

                    true
                })
        });
    }
}

/// What a reset does, also to the changes that Steam does not have yet.
fn reset_text(unstored: usize) -> String {
    let done = "Every statistic goes back to where a new player starts. Steam does this at once, and \
                it cannot be undone.";

    if unstored == 0 {
        return done.to_owned();
    }

    format!(
        "{done} It also drops {} not stored yet.",
        count(unstored, "change that is", "changes that are"),
    )
}

/// What locking the achievements that are to be locked loses.
fn loss_text(editor: &Editor) -> String {
    let locked: Vec<_> = editor
        .to_be_locked()
        .map(|place| &editor.game().achievements[place])
        .collect();

    let lost = match locked.as_slice() {
        [one] => format!(
            "Locking {} erases the date it was unlocked{}.",
            one.name,
            one.unlocked_at
                .map_or_default(|at| format!(", {}", date(at))),
        ),
        many => format!(
            "Locking {} achievements erases the dates they were unlocked.",
            many.len()
        ),
    };

    format!("{lost} Steam keeps no copy, and unlocking again later sets a new date.")
}

#[cfg(test)]
mod tests {
    use super::reset_text;

    #[test]
    fn a_reset_says_what_else_it_drops() {
        assert!(reset_text(0).ends_with("cannot be undone."));
        assert!(reset_text(1).ends_with("It also drops 1 change that is not stored yet."));
        assert!(reset_text(30).ends_with("It also drops 30 changes that are not stored yet."));
    }
}
