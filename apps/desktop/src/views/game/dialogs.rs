//! What is asked before something is lost. Nothing else interrupts the player.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::prelude::*;
use gpui_kit::{Context, SharedString, Window};
use samrr_core::Editor;

use super::view::{GameView, Task};
use crate::helpers::{Question, answers, date, told};
use crate::language::{say, say_number, say_with};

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
            title: say_number(
                "ask.store",
                editor.change_count(),
                &[("game", &self.app.name)],
            ),
            explanation: loss_text(editor),
            never_mind: say("cancel"),
            answer: say_number("ask.store.go", editor.lock_count(), &[]),
        };

        question.ask(
            |this: &mut Self, window, cx| this.start(Task::Store, window, cx),
            window,
            cx,
        );
    }

    /// How much is lost when the changes go, in words.
    fn unstored_text(&self) -> String {
        say_number("ask.unstored", self.change_count(), &[])
    }

    /// What is asked before the game is left with its changes.
    pub(crate) fn leaving(&self) -> Question {
        Question {
            title: say_with("ask.leave", &[("game", &self.app.name)]),
            explanation: self.unstored_text(),
            never_mind: say("ask.leave.stay"),
            answer: say("ask.leave.go").to_owned(),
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
            title: say("ask.reload").to_owned(),
            explanation: self.unstored_text(),
            never_mind: say("cancel"),
            answer: say("ask.reload.go").to_owned(),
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
        let title = SharedString::from(say_with("ask.reset", &[("game", &self.app.name)]));
        let explanation = SharedString::from(reset_text(self.change_count()));
        let this = cx.weak_entity();
        let ticked = cx.new(|_| false);

        window.open_alert_dialog(cx, move |alert, _, cx| {
            let this = this.clone();
            let achievements_too = *ticked.read(cx);
            let ticking = ticked.clone();

            told(alert, title.clone(), explanation.clone(), cx)
                .child(
                    Checkbox::new("reset-achievements")
                        .label(say("ask.reset.too"))
                        .checked(achievements_too)
                        .cursor_pointer()
                        .on_change(move |on, window, cx| {
                            ticking.update(cx, |ticked, _| *ticked = *on);
                            window.refresh();
                        }),
                )
                .footer(answers(
                    say("cancel"),
                    if achievements_too {
                        say("ask.reset.go.all")
                    } else {
                        say("ask.reset.go")
                    },
                    move |window, cx| {
                        // Once the game is closed, there is nothing left to do it to.
                        let _ = this.update(cx, |this, cx| {
                            this.start(Task::Reset { achievements_too }, window, cx);
                        });
                    },
                ))
        });
    }
}

/// What a reset does, also to the changes that Steam does not have yet.
fn reset_text(unstored: usize) -> String {
    let done = say("ask.reset.text");

    if unstored == 0 {
        return done.to_owned();
    }

    format!("{done} {}", say_number("ask.reset.drops", unstored, &[]))
}

/// What locking the achievements that are to be locked loses.
fn loss_text(editor: &Editor) -> String {
    let locked: Vec<_> = editor
        .to_be_locked()
        .map(|place| &editor.game().achievements[place])
        .collect();

    let lost = match locked.as_slice() {
        [one] => one.unlocked_at.map_or_else(
            || say_with("ask.lose.this", &[("name", &one.name)]),
            |at| {
                say_with(
                    "ask.lose.this.date",
                    &[("name", &one.name), ("date", &date(at))],
                )
            },
        ),
        many => say_number("ask.lose.many", many.len(), &[]),
    };

    format!("{lost} {}", say("ask.lose.end"))
}

#[cfg(test)]
mod tests {
    use samrr_core::{Achievement, Game};

    use super::*;

    #[test]
    fn a_date_that_steam_does_not_say_is_lost_all_the_same() {
        let mut editor = Editor::new(Game {
            achievements: vec![Achievement {
                name: "First Light".to_owned(),
                unlocked: true,
                unlocked_at: None,
                ..Achievement::default()
            }],
            ..Game::default()
        });
        editor.set_all_unlocked(vec![0], false);

        let said = loss_text(&editor);
        assert!(
            said.starts_with("Locking First Light erases the date it was unlocked. "),
            "{said}"
        );
    }

    #[test]
    fn a_reset_says_what_else_it_drops() {
        assert!(reset_text(0).ends_with("cannot be undone."));
        assert!(reset_text(1).ends_with("It also drops 1 change that is not stored yet."));
        assert!(reset_text(30).ends_with("It also drops 30 changes that are not stored yet."));
    }
}
