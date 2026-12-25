//! What is to change, and storing it.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, TestSupportExt as _, div, px};

use super::view::{GameView, Task};
use crate::helpers::count;

impl GameView {
    /// The bar that says what is to change, or what went wrong, for as long as either is so.
    pub(super) fn render_store_bar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let changes = self.change_count();
        let mistakes = self.mistake_count();
        let resetting = matches!(self.task, Some(Task::Reset { .. }));

        if changes == 0 && mistakes == 0 && self.error.is_none() && !resetting {
            return None;
        }

        let theme = cx.theme();
        let (text, wrong) = if let Some(error) = &self.error {
            (error.message.clone(), true)
        } else if resetting {
            ("Resetting in Steam…".to_owned(), false)
        } else if mistakes > 0 {
            let values = count(mistakes, "value is", "values are");
            let place = if mistakes == 1 {
                "note beside it"
            } else {
                "notes beside them"
            };

            (format!("{values} not allowed. See the {place}."), true)
        } else {
            (
                format!("{} not stored yet", count(changes, "change", "changes")),
                false,
            )
        };

        let bar = h_flex()
            .id("store-bar")
            .test_support()
            .flex_none()
            .h(px(52.))
            .px_5()
            .gap_2()
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .text_sm()
            .when(wrong, |bar| {
                bar.child(
                    Icon::new(IconName::CircleAlert)
                        .small()
                        .text_color(theme.danger),
                )
            })
            .child(
                div()
                    .id("store-text")
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(text),
            )
            .child(
                Button::new("discard")
                    .ghost()
                    .small()
                    .label(if changes == 0 && mistakes == 0 {
                        "Dismiss"
                    } else {
                        "Discard"
                    })
                    .disabled(self.task.is_some())
                    .on_click(cx.listener(|this, _, _, cx| this.discard(cx))),
            )
            .when(changes > 0, |bar| {
                bar.child(
                    Button::new("store")
                        .primary()
                        .small()
                        .label("Store in Steam")
                        .loading(self.task == Some(Task::Store))
                        .disabled(!self.can_store())
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.store(window, cx);
                        })),
                )
            });

        Some(bar)
    }
}
