//! The statistics of the game.

use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Div, Entity, Pixels, SharedString, Subscription, TestSupportExt as _, Window, div, px,
    relative, uniform_list,
};
use samrr_core::{Stat, StatError, StatRules};

use super::view::GameView;
use crate::helpers::{Clickable as _, bone, notice, text_bone};

/// How high a row is.
const ROW: Pixels = px(56.);

/// How wide the column is of what Steam has.
const NOW: Pixels = px(110.);

/// How wide the column is of what is written.
const NEW: Pixels = px(150.);

/// How wide the column is of taking it back.
const UNDO: Pixels = px(48.);

/// The field a statistic is written in.
pub(super) struct StatField {
    input: Entity<InputState>,

    /// Why what is written in it is not allowed, when it is not.
    pub error: Option<StatError>,

    _subscription: Subscription,
}

impl GameView {
    /// The statistics as a table, each with the field it is written in.
    pub(super) fn render_stats(&self, cx: &mut Context<Self>) -> Div {
        let stats = self
            .editor
            .as_ref()
            .map_or(0, |editor| editor.game().stats.len());

        if stats == 0 && !self.is_loading() {
            return notice(
                IconName::ChartNoAxesColumn,
                "No statistics",
                "This game only has achievements.",
                cx,
            );
        }

        let theme = cx.theme();

        v_flex()
            .size_full()
            .child(
                div()
                    .flex_none()
                    .px_5()
                    .py_3()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child("Games act on these numbers. A wrong one can unlock or break things."),
            )
            .child(
                h_flex()
                    .flex_none()
                    .h(px(32.))
                    .px_5()
                    .gap_4()
                    .border_b_1()
                    .border_color(theme.border)
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(div().flex_1().min_w_0().child("Statistic"))
                    .child(div().flex_none().w(NOW).text_right().child("In Steam now"))
                    .child(div().flex_none().w(NEW).child("New value"))
                    .child(div().flex_none().w(UNDO)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(if self.is_loading() {
                        render_bones(cx).into_any_element()
                    } else {
                        uniform_list("stats", stats, cx.processor(Self::render_stat_rows))
                            .size_full()
                            .track_scroll(&self.stats_scroll)
                            .into_any_element()
                    })
                    .vertical_scrollbar(&self.stats_scroll),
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
        let idle = self.task.is_none();

        let field = self.field(place, window, cx);
        let error = field.error;
        let input = Input::new(&field.input)
            .id(("stat-value", place))
            .aria_label(stat.name.clone())
            .disabled(!idle);

        let theme = cx.theme();
        let (note, color) = match error {
            Some(error) => (
                format!(
                    "{}. Not stored until it fits.",
                    capitalized(&error.to_string())
                ),
                theme.danger,
            ),
            None if changed => (format!("Will change from {}", stat.value), theme.link),
            None => (rules_text(&stat), theme.muted_foreground),
        };
        let id = SharedString::from(stat.id.clone());

        let row = h_flex()
            .id(("stat", place))
            .w_full()
            .h(ROW)
            .px_5()
            .gap_4()
            .border_b_1()
            .border_color(theme.border)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .id(("stat-name", place))
                            .test_support()
                            .text_sm()
                            .font_medium()
                            .truncate()
                            .child(SharedString::from(stat.name.clone()))
                            // What the game calls it says more than its name at times.
                            .when(stat.name != stat.id, |name| {
                                name.tooltip(move |window, cx| {
                                    Tooltip::new(id.clone()).build(window, cx)
                                })
                            }),
                    )
                    .child(div().text_xs().truncate().text_color(color).child(note)),
            )
            .child(
                div()
                    .flex_none()
                    .w(NOW)
                    .text_sm()
                    .text_right()
                    .truncate()
                    .child(stat.value.to_string()),
            )
            .child(
                div()
                    .flex_none()
                    .w(NEW)
                    .when(!stat.rules.protected, |cell| cell.child(input)),
            )
            .child(
                div()
                    .flex_none()
                    .w(UNDO)
                    .when(changed || error.is_some(), |cell| {
                        cell.child(
                            Button::new(("undo-stat", place))
                                .ghost()
                                .xsmall()
                                .label("Undo")
                                .accessibility_label(format!("Undo the change to {}", stat.name))
                                .clickable(idle)
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.revert_stat(place, cx)),
                                ),
                        )
                    }),
            );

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
        let error = self
            .editor
            .as_mut()
            .and_then(|editor| editor.set_stat(place, written).err());

        self.fields
            .entry(place)
            .and_modify(|field| field.error = error);

        self.stored = None;
        cx.notify();
    }
}

/// The rows of statistics that are still to come, more than a window has room for.
fn render_bones(cx: &gpui_kit::App) -> impl IntoElement {
    let line = cx.theme().border;

    v_flex()
        .id("stats-loading")
        .test_support()
        .size_full()
        .overflow_hidden()
        .children((0..40).map(|row| {
            h_flex()
                .flex_none()
                .w_full()
                .h(ROW)
                .px_5()
                .gap_4()
                .border_b_1()
                .border_color(line)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .child(div().w(relative(0.6)).child(text_bone(row, px(12.))))
                        .child(div().w(relative(0.5)).child(text_bone(row + 3, px(10.)))),
                )
                .child(
                    h_flex()
                        .flex_none()
                        .w(NOW)
                        .justify_end()
                        .child(bone(px(36.), px(12.))),
                )
                .child(bone(NEW, px(32.)))
                .child(div().flex_none().w(UNDO))
        }))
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

    let rules: Vec<_> = rules.into_iter().flatten().collect();

    if rules.is_empty() {
        return "Any number".to_owned();
    }

    capitalized(&rules.join(", "))
}

/// A text with its first letter in upper case.
fn capitalized(text: &str) -> String {
    let mut letters = text.chars();

    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}
