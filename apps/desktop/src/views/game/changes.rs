//! Everything that is to be stored, in one place and in words.

use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, ElementId, Hsla, SharedString, TestSupportExt as _, Window, div, px,
    uniform_list,
};
use samrr_core::Editor;

use super::view::{GameView, Task};
use crate::actions::StoreChanges;
use crate::helpers::{Clickable as _, count, date};

/// How wide the pane is.
const WIDTH: f32 = 280.;

/// Something that is to change.
#[derive(Debug, Clone, Copy)]
enum Change {
    /// The achievement at a place is to be unlocked or locked.
    Achievement(usize),

    /// The statistic at a place is to be set.
    Stat(usize),
}

/// What is to change, with what loses something first.
fn changes(editor: &Editor) -> Vec<Change> {
    let (unlocked, locked): (Vec<_>, Vec<_>) = editor
        .changed_achievements()
        .partition(|place| editor.is_unlocked(*place));

    locked
        .into_iter()
        .chain(unlocked)
        .map(Change::Achievement)
        .chain(editor.changed_stats().map(|(place, _)| Change::Stat(place)))
        .collect()
}

impl GameView {
    /// The pane that lists what is to change, and stores it.
    pub(super) fn render_changes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let changed = self.change_count();
        let theme = cx.theme();

        let (title, explanation) = match self.task {
            Some(Task::Reset { .. }) => ("Resetting in Steam…".to_owned(), ""),
            _ if changed == 0 => (
                "No changes".to_owned(),
                "What you change is listed here first.",
            ),
            _ => (
                format!("{} not stored", count(changed, "change", "changes")),
                "Steam changes only when you store.",
            ),
        };

        v_flex()
            .id("changes")
            .test_support()
            .flex_none()
            .w(px(WIDTH))
            .h_full()
            .border_l_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(
                v_flex()
                    .flex_none()
                    .px_4()
                    .pt_4()
                    .pb_3()
                    .child(
                        div()
                            .id("changes-title")
                            .test_support()
                            .font_semibold()
                            .child(title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(explanation),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(
                        uniform_list(
                            "change-list",
                            changed,
                            cx.processor(Self::render_change_rows),
                        )
                        .size_full()
                        .track_scroll(&self.changes_scroll),
                    )
                    .vertical_scrollbar(&self.changes_scroll),
            )
            .child(self.render_store(cx))
    }

    /// The rows of the changes that are in sight.
    fn render_change_rows(
        &mut self,
        rows: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(editor) = &self.editor else {
            return Vec::new();
        };

        changes(editor)
            .into_iter()
            .skip(rows.start)
            .take(rows.len())
            .filter_map(|change| self.render_change(change, cx))
            .collect()
    }

    /// A change on its row, with the way to take it back.
    fn render_change(&self, change: Change, cx: &mut Context<Self>) -> Option<AnyElement> {
        let editor = self.editor.as_ref()?;
        let game = editor.game();
        let (will_change, will_be_lost) = (cx.theme().link, cx.theme().danger);

        let (id, name, says, color): (ElementId, _, String, Hsla) = match change {
            Change::Achievement(place) => {
                let achievement = game.achievements.get(place)?;
                let (says, color) = if editor.is_unlocked(place) {
                    ("Unlock".to_owned(), will_change)
                } else {
                    let lost = achievement.unlocked_at.map(date);
                    let says =
                        lost.map_or_else(|| "Lock".to_owned(), |day| format!("Lock, loses {day}"));

                    (says, will_be_lost)
                };

                (
                    ("drop-achievement", place).into(),
                    &achievement.name,
                    says,
                    color,
                )
            }
            Change::Stat(place) => {
                let stat = game.stats.get(place)?;
                let says = format!("{} to {}", stat.value, editor.stat_value(place)?);

                (("drop-stat", place).into(), &stat.name, says, will_change)
            }
        };

        let row = h_flex()
            .w_full()
            .h(px(52.))
            .pl_4()
            .pr_3()
            .gap_2()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .font_medium()
                            .truncate()
                            .child(SharedString::from(name.clone())),
                    )
                    .child(div().text_xs().truncate().text_color(color).child(says)),
            )
            .child(
                Button::new(id)
                    .ghost()
                    .xsmall()
                    .icon(IconName::X)
                    .tooltip("Undo this change")
                    .accessibility_label(format!("Undo the change to {name}"))
                    .clickable(self.task.is_none())
                    .on_click(cx.listener(move |this, _, _, cx| match change {
                        Change::Achievement(place) => this.revert_achievement(place, cx),
                        Change::Stat(place) => this.revert_stat(place, cx),
                    })),
            );

        Some(row.into_any_element())
    }

    /// What is worth knowing before storing, and storing.
    fn render_store(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let changed = self.change_count();
        let mistakes = self.mistake_count();
        let locks = self.editor.as_ref().map_or(0, Editor::lock_count);
        let danger = cx.theme().danger;

        let warnings = [
            self.error.as_ref().map(|error| error.message.clone()),
            (locks > 0).then(|| {
                format!(
                    "{} will be lost",
                    count(locks, "unlock date", "unlock dates")
                )
            }),
            (mistakes > 0).then(|| {
                format!(
                    "{} not fit{}",
                    count(mistakes, "statistic does", "statistics do"),
                    if changed > 0 {
                        " and will be left out"
                    } else {
                        ""
                    },
                )
            }),
        ];

        v_flex()
            .flex_none()
            .gap_2()
            .p_4()
            .border_t_1()
            .border_color(cx.theme().border)
            .children(
                warnings
                    .into_iter()
                    .flatten()
                    .enumerate()
                    .map(|(place, text)| {
                        div()
                            .id(("store-warning", place))
                            .test_support()
                            .text_xs()
                            .text_color(danger)
                            .child(text)
                    }),
            )
            .child(
                Button::new("store")
                    .primary()
                    .tooltip_with_action("Store in Steam what is listed here", &StoreChanges, None)
                    .label(if changed == 0 {
                        "Store".to_owned()
                    } else {
                        format!("Store {}", count(changed, "change", "changes"))
                    })
                    .loading(self.task == Some(Task::Store))
                    .clickable(self.can_store())
                    .on_click(cx.listener(|this, _, window, cx| this.store(window, cx))),
            )
            .when(
                changed > 0 || mistakes > 0 || self.error.is_some(),
                |this| {
                    this.child(
                        Button::new("discard")
                            .ghost()
                            .label(if changed == 0 && mistakes == 0 {
                                "Dismiss"
                            } else {
                                "Discard all"
                            })
                            .clickable(self.task.is_none())
                            .on_click(cx.listener(|this, _, _, cx| this.discard(cx))),
                    )
                },
            )
    }
}
