//! The game that is open: where the player stands with it, and what is to change.

use std::collections::{HashMap, HashSet};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariant};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::list::{ListEvent, ListState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, IndexPath, WindowExt as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, Focusable as _, SharedString, Subscription,
    UniformListScrollHandle, Window, div,
};
use samrr_agent::{Agent, AgentError, AgentErrorKind};
use samrr_core::{
    AchievementFilter, BulkAction, Editor, Game, ProtectedError, visible_achievements,
};
use samrr_library::App;

use super::achievements::AchievementsDelegate;
use super::stats::StatField;
use crate::helpers::{count, error_title, notice};
use crate::services::{Connection, Connector, Pictures, ask};

/// What Steam is being asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Task {
    /// Where the player stands.
    Load,

    /// To store the changes.
    Store,

    /// To reset the statistics, and the achievements too when it says so.
    Reset {
        /// Whether the achievements are locked too.
        achievements_too: bool,
    },
}

/// Which side of the game is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Page {
    /// Its achievements.
    #[default]
    Achievements,

    /// Its statistics.
    Stats,
}

/// The game that is open.
pub struct GameView {
    pub(super) app: App,
    connection: Connection,

    /// The game with what is to change, or `None` until Steam gave it for the first time.
    pub(super) editor: Option<Editor>,

    /// What Steam is being asked for, when it is.
    pub(super) task: Option<Task>,

    /// What went wrong last, until something else is asked for.
    pub(super) error: Option<AgentError>,

    pub(super) page: Page,

    pub(super) filter: AchievementFilter,
    pub(super) search: Entity<InputState>,
    pub(super) achievements: Entity<ListState<AchievementsDelegate>>,

    /// The hidden achievements whose description the player asked for.
    pub(super) revealed: HashSet<usize>,

    /// Whether statistics can be changed, which has to be asked for.
    pub(super) can_edit_stats: bool,

    /// The fields statistics are written in, by the place of each. One is made when it is
    /// first shown.
    pub(super) fields: HashMap<usize, StatField>,

    pub(super) stats_scroll: UniformListScrollHandle,

    _subscriptions: Vec<Subscription>,
}

impl GameView {
    /// Open a game, and ask Steam where the player stands with it.
    pub(crate) fn new(app: App, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let pictures = Pictures::global(cx);
        let connection = Connector::global(cx).connect(Some(app.id));
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search achievements")
                .clean_on_escape()
        });
        let delegate = AchievementsDelegate::new(cx.weak_entity());
        let achievements = cx.new(|cx| ListState::new(delegate, window, cx));

        let subscriptions = vec![
            cx.subscribe_in(&search, window, |this, search, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.filter.query = search.read(cx).value().to_string();
                    this.refresh(cx);
                }
            }),
            cx.subscribe_in(&achievements, window, |this, list, event, window, cx| {
                if let ListEvent::Confirm(IndexPath { row, .. }) = event
                    && let Some(place) = list.read(cx).delegate().place(*row)
                {
                    this.toggle_achievement(place, window, cx);
                }
            }),
            // The rows are drawn by the list, so it is the one to draw again.
            cx.observe(&pictures, |this, _, cx| {
                this.achievements.update(cx, |_, cx| cx.notify());
                cx.notify();
            }),
        ];

        let mut this = Self {
            app,
            connection,
            editor: None,
            task: None,
            error: None,
            page: Page::default(),
            filter: AchievementFilter::default(),
            search,
            achievements,
            revealed: HashSet::new(),
            can_edit_stats: false,
            fields: HashMap::new(),
            stats_scroll: UniformListScrollHandle::new(),
            _subscriptions: subscriptions,
        };

        this.start(Task::Load, window, cx);
        this
    }

    /// The app that is open.
    #[must_use]
    pub fn app(&self) -> &App {
        &self.app
    }

    /// The game with what is to change, or `None` until Steam gave it for the first time.
    #[must_use]
    pub fn editor(&self) -> Option<&Editor> {
        self.editor.as_ref()
    }

    /// How many changes Steam does not have yet.
    #[must_use]
    pub fn change_count(&self) -> usize {
        self.editor.as_ref().map_or(0, Editor::change_count)
    }

    /// What went wrong last, until something else is asked for.
    #[must_use]
    pub fn error(&self) -> Option<&AgentError> {
        self.error.as_ref()
    }

    /// Whether Steam is being asked for something.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        self.task.is_some()
    }

    /// How many statistics have something written in their field that is not allowed.
    pub(super) fn mistake_count(&self) -> usize {
        self.fields
            .values()
            .filter(|field| field.error.is_some())
            .count()
    }

    /// Whether the changes can be stored now.
    pub(super) fn can_store(&self) -> bool {
        self.task.is_none() && self.change_count() > 0 && self.mistake_count() == 0
    }

    /// Store the changes, when they can be.
    pub(crate) fn store(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.can_store() {
            self.start(Task::Store, window, cx);
        }
    }

    /// Go to the field that searches the achievements.
    pub(crate) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page = Page::Achievements;
        self.search.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Ask Steam for something, unless it is still at what it was asked for before.
    pub(super) fn start(&mut self, task: Task, window: &mut Window, cx: &mut Context<Self>) {
        if self.task.is_some() {
            return;
        }

        let changes = self.editor.as_ref().map_or_default(Editor::changes);
        let stored = changes.len();
        let connection = self.connection.clone();

        self.task = Some(task);
        self.error = None;
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            let game = ask(connection, move |agent: &mut Agent| match task {
                Task::Load => agent.load(),
                Task::Store => agent.store(changes),
                Task::Reset { achievements_too } => agent.reset(achievements_too),
            })
            .await;

            // When the game was closed meanwhile, there is nobody to tell.
            let _ = this.update_in(cx, |this, window, cx| this.finish(game, stored, window, cx));
        })
        .detach();
    }

    /// Take in what Steam answered. What went wrong leaves the changes as they are, to be
    /// put right and stored again.
    fn finish(
        &mut self,
        game: Result<Game, AgentError>,
        stored: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let task = self.task.take();

        match game {
            Ok(game) => {
                self.show(game, cx);

                let done = match task {
                    Some(Task::Store) => Some(format!(
                        "Stored {} in Steam",
                        count(stored, "change", "changes")
                    )),
                    Some(Task::Reset { .. }) => Some("Reset in Steam".to_owned()),
                    Some(Task::Load) | None => None,
                };

                if let Some(done) = done {
                    window.push_notification(Notification::success(done), cx);
                }
            }
            Err(error) => {
                self.error = Some(error);
                cx.notify();
            }
        }
    }

    /// Show a game with nothing changed.
    fn show(&mut self, game: Game, cx: &mut Context<Self>) {
        if self.editor.is_none() && game.achievements.is_empty() {
            self.page = Page::Stats;
        }

        self.editor = Some(Editor::new(game));
        self.fields.clear();
        self.refresh(cx);
    }

    /// Show the achievements the filter lets through, as they are now.
    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        let shown = self
            .editor
            .as_ref()
            .map_or_default(|editor| visible_achievements(editor, &self.filter));

        self.achievements.update(cx, |list, cx| {
            list.delegate_mut().shown = shown;
            cx.notify();
        });
        cx.notify();
    }

    /// Unlock an achievement that is locked, or lock one that is unlocked, once stored.
    fn toggle_achievement(&mut self, place: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.as_mut().filter(|_| self.task.is_none()) else {
            return;
        };

        if let Err(ProtectedError) = editor.set_unlocked(place, !editor.is_unlocked(place)) {
            window.push_notification(Notification::warning(ProtectedError.to_string()), cx);
        }

        // One that no longer changes leaves the list of those that do only when that list is
        // asked for again, so that a slip can be taken back where it was made.
        self.achievements.update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    /// Do the same to every achievement that is shown.
    pub(super) fn apply_to_shown(
        &mut self,
        action: BulkAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = self.achievements.read(cx).delegate().shown.clone();

        let Some(editor) = self.editor.as_mut().filter(|_| self.task.is_none()) else {
            return;
        };

        let left_out = editor.apply(action, shown);

        if left_out > 0 {
            window.push_notification(
                Notification::info(format!(
                    "{} left as {}: only the game's own servers can change protected ones",
                    count(left_out, "achievement was", "achievements were"),
                    if left_out == 1 { "it is" } else { "they are" },
                )),
                cx,
            );
        }

        self.achievements.update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    /// Show the description of a hidden achievement.
    pub(super) fn reveal(&mut self, place: usize, cx: &mut Context<Self>) {
        self.revealed.insert(place);
        self.achievements.update(cx, |_, cx| cx.notify());
    }

    /// Take everything back to where Steam has it.
    pub(super) fn discard(&mut self, cx: &mut Context<Self>) {
        if let Some(editor) = &mut self.editor {
            editor.discard();
        }

        self.fields.clear();
        self.error = None;
        self.refresh(cx);
    }

    /// Ask Steam again where the player stands. What was changed goes, so ask first.
    pub(crate) fn ask_to_reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.change_count() == 0 && self.mistake_count() == 0 {
            self.start(Task::Load, window, cx);
            return;
        }

        Self::ask_first(
            "Discard changes and reload?",
            format!(
                "{} not stored in Steam yet.",
                match self.change_count() {
                    1 => "1 change is".to_owned(),
                    many => format!("{} are", count(many, "change", "changes")),
                },
            ),
            "Discard and reload",
            Task::Load,
            window,
            cx,
        );
    }

    /// Set the statistics back to where they started. It cannot be undone, so ask first.
    pub(super) fn ask_to_reset(
        &mut self,
        achievements_too: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (title, explanation, answer) = if achievements_too {
            (
                format!("Reset everything in {}?", self.app.name),
                "Every statistic goes back to where it started, and every achievement is \
                 locked. Steam forgets when they were unlocked. This cannot be undone.",
                "Reset everything",
            )
        } else {
            (
                format!("Reset the statistics of {}?", self.app.name),
                "Every statistic goes back to where it started. Achievements stay as they are. \
                 This cannot be undone.",
                "Reset statistics",
            )
        };

        Self::ask_first(
            title,
            explanation,
            answer,
            Task::Reset { achievements_too },
            window,
            cx,
        );
    }

    /// Ask whether something that loses what there is can go ahead.
    fn ask_first(
        title: impl Into<SharedString>,
        explanation: impl Into<SharedString>,
        answer: &'static str,
        task: Task,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (title, explanation) = (title.into(), explanation.into());
        let this = cx.weak_entity();

        window.open_alert_dialog(cx, move |alert, _, _| {
            let this = this.clone();

            alert
                .title(title.clone())
                .description(explanation.clone())
                .confirm()
                .ok_text(answer)
                .ok_variant(ButtonVariant::Danger)
                .cancel_text("Cancel")
                .on_ok(move |_, window, cx| {
                    // Once the game is closed, there is nothing left to do it to.
                    let _ = this.update(cx, |this, cx| {
                        this.discard(cx);
                        this.start(task, window, cx);
                    });

                    true
                })
        });
    }

    /// What is shown until Steam gave the game, or in place of it when Steam did not.
    fn render_without_game(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(error) = self.error.as_ref().filter(|_| self.task.is_none()) else {
            return v_flex()
                .id("game-loading")
                .size_full()
                .items_center()
                .justify_center()
                .gap_3()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(Spinner::new())
                .child("Asking Steam…")
                .into_any_element();
        };

        let (icon, explanation) = match error.kind {
            AgentErrorKind::NothingToManage => (
                IconName::Trophy,
                format!("{} has no achievements and no statistics.", self.app.name),
            ),
            AgentErrorKind::NotRunning => (
                IconName::Unplug,
                "Start Steam, sign in, and try again.".to_owned(),
            ),
            _ => (IconName::TriangleAlert, error.message.clone()),
        };

        notice(icon, error_title(error.kind), explanation, cx)
            .id("game-failure")
            .when(error.kind != AgentErrorKind::NothingToManage, |this| {
                this.child(
                    Button::new("try-game-again")
                        .mt_4()
                        .label("Try again")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.start(Task::Load, window, cx);
                        })),
                )
            })
            .into_any_element()
    }
}

impl Render for GameView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = if self.editor.is_none() {
            self.render_without_game(cx)
        } else {
            let page = match self.page {
                Page::Achievements => self.render_achievements(cx).into_any_element(),
                Page::Stats => self.render_stats(window, cx).into_any_element(),
            };

            v_flex()
                .size_full()
                .child(self.render_tabs(cx))
                .child(div().flex_1().min_h_0().child(page))
                .children(self.render_store_bar(cx))
                .into_any_element()
        };

        v_flex()
            .id("game")
            .size_full()
            .child(self.render_header(cx))
            .child(div().flex_1().min_h_0().child(content))
    }
}
