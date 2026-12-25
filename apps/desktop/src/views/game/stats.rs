//! The statistics of the game.

use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Entity, SharedString, Subscription, Window, div, px, uniform_list};
use samrr_core::{Stat, StatError, StatRules};

use super::view::GameView;
use crate::helpers::{change_mark, notice};

/// The field a statistic is written in.
pub(super) struct StatField {
    input: Entity<InputState>,

    /// Why what is written in it is not allowed, when it is not.
    pub error: Option<StatError>,

    _subscription: Subscription,
}

impl GameView {
    /// The statistics, and what stands between them and a careless change.
    pub(super) fn render_stats(&self, _: &mut Window, cx: &mut Context<Self>) -> Div {
        let stats = self
            .editor
            .as_ref()
            .map_or(0, |editor| editor.game().stats.len());

        if stats == 0 {
            return notice(
                IconName::ChartNoAxesColumn,
                "No statistics",
                "This game only has achievements.",
                cx,
            );
        }

        v_flex().size_full().child(self.render_guard(cx)).child(
            div()
                .flex_1()
                .min_h_0()
                .relative()
                .pl_3()
                .pr_1()
                .child(
                    uniform_list("stats", stats, cx.processor(Self::render_stat_rows))
                        .size_full()
                        .track_scroll(&self.stats_scroll),
                )
                .vertical_scrollbar(&self.stats_scroll),
        )
    }

    /// The switch that lets statistics be changed.
    fn render_guard(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .flex_none()
            .gap_3()
            .mx_5()
            .my_3()
            .px_3()
            .py_2()
            .rounded(px(6.))
            .bg(cx.theme().muted)
            .text_sm()
            .child(
                Switch::new("edit-stats")
                    .small()
                    .checked(self.can_edit_stats)
                    .accessibility_label("Edit statistics")
                    .on_change(cx.listener(|this, checked: &bool, _, cx| {
                        this.can_edit_stats = *checked;
                        cx.notify();
                    })),
            )
            .child(div().font_medium().child("Edit statistics"))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(cx.theme().muted_foreground)
                    .child("Games act on these numbers. A wrong one can unlock or break things."),
            )
    }

    /// The rows of the statistics that are in sight.
    fn render_stat_rows(
        &mut self,
        places: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<gpui_kit::AnyElement> {
        places
            .filter_map(|place| self.render_stat(place, window, cx))
            .collect()
    }

    /// A statistic on its row, with the field it is written in.
    fn render_stat(
        &mut self,
        place: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        let editor = self.editor.as_ref()?;
        let stat = editor.game().stats.get(place)?.clone();
        let changed = editor.is_stat_changed(place);
        let editable = self.can_edit_stats && !stat.rules.protected && self.task.is_none();

        let field = self.field(place, window, cx);
        let error = field.error;
        let input = Input::new(&field.input)
            .id(("stat-value", place))
            .aria_label(stat.name.clone())
            .small()
            .w(px(150.))
            .disabled(!editable);

        let theme = cx.theme();
        let note = match error {
            Some(error) => div()
                .text_color(theme.danger)
                .child(capitalized(&error.to_string())),
            None => div()
                .text_color(theme.muted_foreground)
                .child(rules_text(&stat)),
        };

        let row = h_flex()
            .id(("stat", place))
            .w_full()
            .h(px(56.))
            .pl_2()
            // The scrollbar is drawn over the end of the row.
            .pr_4()
            .gap_4()
            .rounded(px(6.))
            .relative()
            .when(changed, |row| row.child(change_mark(cx)))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .font_medium()
                            .truncate()
                            .child(SharedString::from(stat.name.clone())),
                    )
                    .when(stat.name != stat.id, |names| {
                        names.child(
                            div()
                                .text_xs()
                                .truncate()
                                .text_color(theme.muted_foreground)
                                .child(SharedString::from(stat.id.clone())),
                        )
                    }),
            )
            .when(stat.rules.protected, |row| {
                row.child(
                    Icon::new(IconName::Lock)
                        .small()
                        .text_color(theme.muted_foreground),
                )
            })
            .child(note.flex_none().text_xs())
            .child(input);

        Some(row.into_any_element())
    }

    /// The field a statistic is written in, made when it is first shown.
    fn field(&mut self, place: usize, window: &mut Window, cx: &mut Context<Self>) -> &StatField {
        let value = self
            .editor
            .as_ref()
            .and_then(|editor| editor.stat_value(place));

        self.fields.entry(place).or_insert_with(|| {
            let value = value.map_or_default(|value| value.to_string());
            let input = cx.new(|cx| InputState::new(window, cx).default_value(value));

            let subscription = cx.subscribe_in(&input, window, move |this, input, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let written = input.read(cx).value();
                    this.write_stat(place, &written, cx);
                }
            });

            StatField {
                input,
                error: None,
                _subscription: subscription,
            }
        })
    }

    /// Set a statistic to what was written in its field, or keep why it cannot be.
    fn write_stat(&mut self, place: usize, written: &str, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor else {
            return;
        };

        let error = editor.set_stat(place, written).err();

        if let Some(field) = self.fields.get_mut(&place) {
            field.error = error;
        }

        cx.notify();
    }
}

/// What a statistic may be set to, in words.
fn rules_text(stat: &Stat) -> String {
    let StatRules {
        min,
        max,
        max_change,
        increment_only,
        protected,
    } = stat.rules;

    if protected {
        return "Only the game's servers can change it".to_owned();
    }

    let range = match (min, max) {
        (Some(min), Some(max)) => Some(format!("{min} to {max}")),
        (Some(min), None) => Some(format!("At least {min}")),
        (None, Some(max)) => Some(format!("At most {max}")),
        (None, None) => None,
    };

    let rules = [
        range,
        increment_only.then(|| "only grows".to_owned()),
        max_change.map(|change| format!("by {change} at a time")),
    ];

    capitalized(&rules.into_iter().flatten().collect::<Vec<_>>().join(", "))
}

/// A text with its first letter in upper case.
fn capitalized(text: &str) -> String {
    let mut letters = text.chars();

    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}
