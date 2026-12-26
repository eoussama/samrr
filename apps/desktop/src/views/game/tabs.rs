//! The two sides of the game, and what was stored last.

use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, SharedString, TestSupportExt as _, div, px};

use super::view::{GameView, Page, Task};
use crate::helpers::{Clickable as _, button, spoken};
use crate::language::{Directed as _, h_flex, say, say_with};

impl GameView {
    /// The two sides of the game, each with how much of it is to change.
    pub(super) fn render_tabs(&self, wide: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let (achievements, stats) = self.editor.as_ref().map_or((0, 0), |editor| {
            (
                editor.changed_achievements().count(),
                editor.changed_stats().count(),
            )
        });

        TabBar::new("pages")
            .underline()
            .px_5()
            .selected_index(match self.page {
                Page::Achievements => 0,
                Page::Stats => 1,
            })
            .child(
                Tab::new()
                    .cursor_pointer()
                    .label(tab_name(say("achievements"), achievements)),
            )
            .child(
                Tab::new()
                    .cursor_pointer()
                    .label(tab_name(say("statistics"), stats)),
            )
            .when(wide, |bar| {
                bar.suffix(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(say("bar.playing")),
                )
            })
            .on_click(cx.listener(|this, index: &usize, _, cx| {
                this.page = if *index == 0 {
                    Page::Achievements
                } else {
                    Page::Stats
                };
                cx.notify();
            }))
    }

    /// What was stored last, and the way back, until something else is changed.
    pub(super) fn render_stored(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let stored = self.stored.as_ref()?;
        let theme = cx.theme();

        let line = h_flex()
            .id("stored")
            .test_support()
            .flex_none()
            .gap_3()
            .mx_5()
            .mt_3()
            .pad_start(px(12.))
            .pad_end(px(8.))
            .h(px(38.))
            .rounded(px(6.))
            .bg(theme.link.opacity(0.1))
            .text_sm()
            .child(
                spoken("stored-text", stored.text.clone())
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .truncate(),
            )
            .when(!stored.undo.is_empty(), |line| {
                line.child(
                    button("undo-stored")
                        .small()
                        .outline()
                        .label(say("undo"))
                        .loading(self.task == Some(Task::Undo))
                        .clickable(self.task.is_none())
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.start(Task::Undo, window, cx);
                        })),
                )
            });

        Some(line)
    }
}

/// The name of a side of the game, with how much of it is to change.
fn tab_name(name: &str, changed: usize) -> SharedString {
    if changed == 0 {
        name.to_owned().into()
    } else {
        say_with("tab.changed", &[("name", &name), ("number", &changed)]).into()
    }
}
