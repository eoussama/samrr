//! What is asked before something is lost. Nothing else interrupts the player.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::prelude::*;
use gpui_kit::{Context, SharedString, Window};
use samrr_core::Editor;

use super::view::{GameView, Task};
use crate::helpers::{answers, count, date};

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

        ask_first(
            format!(
                "Store {} in {}?",
                count(editor.change_count(), "change", "changes"),
                self.app.name,
            ),
            loss_text(editor),
            format!(
                "Store and lose {}",
                count(editor.lock_count(), "date", "dates")
            ),
            |this, window, cx| this.start(Task::Store, window, cx),
            window,
            cx,
        );
    }

    /// How much is lost when the changes go, in words.
    pub(crate) fn unstored_text(&self) -> String {
        match self.change_count() {
            1 => "1 change is not stored in Steam yet.".to_owned(),
            many => format!(
                "{} are not stored in Steam yet.",
                count(many, "change", "changes")
            ),
        }
    }

    /// Ask Steam again where the player stands, unless it is still asked for something. What was
    /// changed goes, so ask first.
    pub(crate) fn ask_to_reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.change_count() == 0 || self.is_busy() {
            self.start(Task::Load, window, cx);
            return;
        }

        ask_first(
            "Discard changes and reload?",
            self.unstored_text(),
            "Discard and reload",
            |this, window, cx| {
                this.discard(cx);
                this.start(Task::Load, window, cx);
            },
            window,
            cx,
        );
    }

    /// Set the statistics back to where they started, and lock the achievements when that is
    /// ticked. Neither can be undone, so ask first.
    pub(super) fn ask_to_reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = SharedString::from(format!("Reset {}?", self.app.name));
        let this = cx.weak_entity();
        let ticked = cx.new(|_| false);

        window.open_alert_dialog(cx, move |alert, _, cx| {
            let this = this.clone();
            let achievements_too = *ticked.read(cx);
            let ticking = ticked.clone();

            alert
                .title(title.clone())
                .description(
                    "Every statistic goes back to where a new player starts. Steam does this at \
                     once, and it cannot be undone.",
                )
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
                    ButtonVariant::Danger,
                ))
                .on_ok(move |_, window, cx| {
                    // Once the game is closed, there is nothing left to do it to.
                    let _ = this.update(cx, |this, cx| {
                        this.discard(cx);
                        this.start(Task::Reset { achievements_too }, window, cx);
                    });

                    true
                })
        });
    }
}

/// What locking the achievements that are to be locked loses.
fn loss_text(editor: &Editor) -> String {
    let locked: Vec<_> = editor
        .changed_achievements()
        .filter(|place| !editor.is_unlocked(*place))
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

/// Ask whether something that loses what there is can go ahead.
fn ask_first(
    title: impl Into<SharedString>,
    explanation: impl Into<SharedString>,
    answer: impl Into<SharedString>,
    go_on: impl Fn(&mut GameView, &mut Window, &mut Context<GameView>) + Clone + 'static,
    window: &mut Window,
    cx: &mut Context<GameView>,
) {
    let (title, explanation, answer) = (title.into(), explanation.into(), answer.into());
    let this = cx.weak_entity();

    window.open_alert_dialog(cx, move |alert, _, _| {
        let (this, go_on) = (this.clone(), go_on.clone());

        alert
            .title(title.clone())
            .description(explanation.clone())
            .footer(answers("Cancel", answer.clone(), ButtonVariant::Danger))
            .on_ok(move |_, window, cx| {
                // Once the game is closed, there is nothing left to do it to.
                let _ = this.update(cx, |this, cx| go_on(this, window, cx));

                true
            })
    });
}
