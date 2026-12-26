//! What Samrr changed in Steam, and when.

use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::NotificationType;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Pixels, SharedString, TestSupportExt as _, UniformListScrollHandle,
    Window, div, px, uniform_list,
};
use samrr_history::{Change, Deed, Entry};

use crate::helpers::{Question, button, date, dialog_title, moment, notice, passing, spoken};
use crate::language::{Directed as _, h_flex, say, say_number, say_with};
use crate::services::Record;

/// How wide it is.
const WIDTH: Pixels = px(640.);

/// How high a line of it is.
const LINE: Pixels = px(34.);

/// How many lines are in sight at once.
const LINES: f32 = 14.;

/// A line of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    /// The game and the time of an entry.
    Entry(usize),

    /// A change of an entry.
    Change(usize, usize),
}

/// What Samrr changed in Steam, and when.
struct HistoryView {
    /// The only game it is about, when it is not about all of them.
    only: Option<u32>,

    /// Everything that was changed, or `None` while it is read.
    entries: Option<Vec<Entry>>,

    /// What is on each line.
    lines: Vec<Line>,

    scroll: UniformListScrollHandle,
}

/// Show what was changed over the window, in one game or in all of them.
pub(crate) fn open_history(only: Option<&samrr_library::App>, window: &mut Window, cx: &mut App) {
    let title = only.map_or_else(
        || SharedString::from(say("history")),
        |app| say_with("history.of", &[("game", &app.name)]).into(),
    );
    let only = only.map(|app| app.id);
    let view = cx.new(|cx| HistoryView::new(only, cx));

    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(dialog_title(title.clone()))
            .close_button(false)
            .w(WIDTH)
            .p(px(20.))
            .child(view.clone())
    });
}

impl HistoryView {
    /// Read what was changed.
    fn new(only: Option<u32>, cx: &mut Context<Self>) -> Self {
        let entries = Record::entries(cx);

        cx.spawn(async move |this, cx| {
            let entries = entries.await;

            // Once it is closed, there is nobody to show it to.
            let _ = this.update(cx, |this, cx| this.show(entries, cx));
        })
        .detach();

        Self {
            only,
            entries: None,
            lines: Vec::new(),
            scroll: UniformListScrollHandle::new(),
        }
    }

    /// Show what was changed in the games it is about.
    fn show(&mut self, mut entries: Vec<Entry>, cx: &mut Context<Self>) {
        entries.retain(|entry| self.only.is_none_or(|only| entry.app_id == only));

        self.lines = entries
            .iter()
            .enumerate()
            .flat_map(|(place, entry)| {
                let changes = (0..entry.changes.len()).map(move |it| Line::Change(place, it));

                [Line::Entry(place)].into_iter().chain(changes)
            })
            .collect();
        self.entries = Some(entries);
        cx.notify();
    }

    /// Forget all of it, once that is what is wanted.
    fn ask_to_clear(window: &mut Window, cx: &mut Context<Self>) {
        let question = Question {
            title: say("history.clear.ask").to_owned(),
            explanation: say("history.clear.text").to_owned(),
            never_mind: say("cancel"),
            answer: say("history.clear.go").to_owned(),
        };

        question.ask(
            |this: &mut Self, window, cx| match Record::clear(cx) {
                Ok(()) => this.show(Vec::new(), cx),
                Err(error) => window.push_notification(passing(NotificationType::Error, error), cx),
            },
            window,
            cx,
        );
    }

    /// The lines that are in sight.
    fn render_lines(
        &mut self,
        lines: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let entries = self.entries.as_deref().unwrap_or_default();

        self.lines[lines]
            .iter()
            .map(|line| match *line {
                Line::Entry(place) => render_entry(place, &entries[place], cx),
                Line::Change(place, change) => render_change(&entries[place].changes[change], cx),
            })
            .collect()
    }
}

impl Render for HistoryView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lines = self.lines.len();

        let list = if self.entries.is_some() && lines == 0 {
            notice(
                "no-history",
                IconName::RotateCcwClock,
                say("history.none"),
                say("history.none.text"),
                cx,
            )
            .test_support()
            .into_any_element()
        } else {
            div()
                .size_full()
                .relative()
                .child(
                    uniform_list("history-lines", lines, cx.processor(Self::render_lines))
                        .size_full()
                        .track_scroll(&self.scroll),
                )
                .vertical_scrollbar(&self.scroll)
                .into_any_element()
        };

        v_flex()
            .id("history")
            .text_start()
            .test_support()
            .gap_3()
            .child(div().h(LINE * LINES).child(list))
            .when(self.only.is_none() && lines > 0, |this| {
                this.child(
                    h_flex().child(
                        button("clear-history")
                            .small()
                            .outline()
                            .label(say("history.clear"))
                            .on_click(
                                cx.listener(|_, _, window, cx| Self::ask_to_clear(window, cx)),
                            ),
                    ),
                )
            })
    }
}

/// The game and the time of an entry, on a line.
fn render_entry(place: usize, entry: &Entry, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let name = deed_text(entry);

    h_flex()
        .h(LINE)
        .w_full()
        .px_3()
        .gap_3()
        .justify_between()
        .bg(theme.title_bar)
        .child(
            spoken(("history-entry", place), name)
                .test_support()
                .min_w_0()
                .truncate()
                .text_sm()
                .font_medium(),
        )
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(moment(entry.at)),
        )
        .into_any_element()
}

/// A change on a line.
fn render_change(change: &Change, cx: &App) -> AnyElement {
    let theme = cx.theme();

    h_flex()
        .h(LINE)
        .w_full()
        .px_3()
        .gap_3()
        .justify_between()
        .text_sm()
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(SharedString::from(change.name().to_owned())),
        )
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(change_text(change)),
        )
        .into_any_element()
}

/// What was done to which game, in words.
fn deed_text(entry: &Entry) -> String {
    let (changes, game) = (entry.changes.len(), &entry.name);

    match entry.deed {
        Deed::Stored => say_number("history.stored", changes, &[("game", game)]),
        Deed::Undone => say_number("history.undone", changes, &[("game", game)]),
        Deed::Reset => say_with("history.reset", &[("game", game)]),
    }
}

/// What came of a change, in words.
fn change_text(change: &Change) -> String {
    match change {
        Change::Unlocked { .. } => say("unlocked").to_owned(),
        Change::Locked { unlocked_at, .. } => unlocked_at.map_or_else(
            || say("locked").to_owned(),
            |at| say_with("history.locked", &[("date", &date(at))]),
        ),
        Change::Set { from, to, .. } => from.map_or_else(
            || say_with("history.set", &[("to", to)]),
            |from| say_with("from_to", &[("from", &from), ("to", to)]),
        ),
    }
}

#[cfg(test)]
mod tests {
    use samrr_core::StatValue;

    use super::*;

    #[test]
    fn says_what_came_of_a_change() {
        let (id, name) = (String::new(), String::new());
        let set = |from| Change::Set {
            id: String::new(),
            name: String::new(),
            from,
            to: StatValue::Integer(7),
        };

        assert_eq!(change_text(&set(Some(StatValue::Integer(3)))), "3 to 7");
        assert_eq!(change_text(&set(None)), "Set to 7");
        assert_eq!(
            change_text(&Change::Locked {
                id,
                name,
                unlocked_at: None,
            }),
            "Locked",
        );
    }
}
