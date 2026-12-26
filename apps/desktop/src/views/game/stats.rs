//! The statistics of the game.

use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::base::LogicalStyledExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Div, Entity, Pixels, SharedString, Subscription, TestSupportExt as _, Window, div, px,
    relative, uniform_list,
};
use samrr_core::{Stat, StatError, StatRules};

use super::table::{ROW, bones, head, undo_button};
use super::view::GameView;
use crate::helpers::{bone, notice, spoken, stat_error_text, text_bone};
use crate::language::{h_flex, say, say_list, say_with};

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
    pub(super) fn render_stats(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let stats = self
            .editor
            .as_ref()
            .map_or(0, |editor| editor.game().stats.len());

        if stats == 0 && !self.is_loading() {
            return div().size_full().child(
                notice(
                    "no-stats",
                    IconName::ChartNoAxesColumn,
                    say("statistics.none"),
                    say("statistics.none.text"),
                    cx,
                )
                .test_support(),
            );
        }

        v_flex()
            .size_full()
            .child(
                div()
                    .flex_none()
                    .px_5()
                    .py_3()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(say("statistics.warning")),
            )
            .child(
                head(cx)
                    .gap_4()
                    .child(div().flex_1().min_w_0().child(say("column.statistic")))
                    .child(
                        div()
                            .flex_none()
                            .w(NOW)
                            .text_end(cx)
                            .child(say("column.now")),
                    )
                    .child(div().flex_none().w(NEW).child(say("column.new")))
                    .child(div().flex_none().w(UNDO)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(if self.is_loading() {
                        render_bones(window, cx).into_any_element()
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
                say_with("statistics.wrong", &[("problem", &stat_error_text(error))]),
                theme.danger,
            ),
            None if changed => (
                say_with("statistics.will", &[("value", &stat.value)]),
                theme.link,
            ),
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
                    .child(
                        spoken(("stat-note", place), note)
                            .text_xs()
                            .truncate()
                            .text_color(color),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .w(NOW)
                    .text_sm()
                    .text_end(cx)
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
                            undo_button(("undo-stat", place), &stat.name, idle).on_click(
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

/// The statistics that are still to come.
fn render_bones(window: &Window, cx: &gpui_kit::App) -> impl IntoElement {
    bones("stats-loading", window, cx, |empty, row| {
        empty
            .gap_4()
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
                    .justify_flex_end()
                    .child(bone(px(36.), px(12.))),
            )
            .child(bone(NEW, px(32.)))
            .child(div().flex_none().w(UNDO))
    })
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
        return say("guarded").to_owned();
    }

    let range = match (min, max) {
        (Some(min), Some(max)) => Some(say_with("rule.between", &[("min", &min), ("max", &max)])),
        (Some(min), None) => Some(say_with("rule.least", &[("min", &min)])),
        (None, Some(max)) => Some(say_with("rule.most", &[("max", &max)])),
        (None, None) => None,
    };

    let rules = [
        range,
        increment_only.then(|| say("rule.grows").to_owned()),
        max_change.map(|change| say_with("rule.step", &[("step", &change)])),
    ];

    let rules: Vec<_> = rules.into_iter().flatten().collect();

    if rules.is_empty() {
        return say("rule.any").to_owned();
    }

    capitalized(&say_list("list.comma", rules))
}

/// A text with its first letter in upper case.
fn capitalized(text: &str) -> String {
    let mut letters = text.chars();

    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}
