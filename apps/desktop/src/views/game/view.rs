//! The game that is open: where the player stands with it, and what is to change.

use std::collections::{BTreeSet, HashMap, HashSet};

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::list::{ListEvent, ListState};
use gpui_kit::component::{IndexPath, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, Focusable as _, Subscription, TestSupportExt as _,
    UniformListScrollHandle, Window, div, px,
};
use samrr_agent::{Agent, AgentError, AgentErrorKind, Outcome};
use samrr_core::{AchievementFilter, Changes, Editor, Game, visible_achievements};
use samrr_history::{Change, Deed, Entry};
use samrr_library::App;

use super::achievements::AchievementsDelegate;
use super::stats::StatField;
use crate::helpers::{button, error_text, error_title, notice, now};
use crate::language::{h_flex, say, say_number, say_with};
use crate::services::{Connection, Connector, Pictures, Record, ask, when_spoken};

/// Whether the window has room for what can be done without.
pub(crate) fn is_wide(window: &Window) -> bool {
    window.viewport_size().width >= px(1040.)
}

/// What Steam is being asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Task {
    /// Where the player stands.
    Load,

    /// To store the changes.
    Store,

    /// To take back what was stored last.
    Undo,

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

/// What was done in Steam last, and the way back.
#[derive(Debug, Clone)]
pub(super) struct Stored {
    /// What was done.
    deed: Deed,

    /// How many changes were made.
    made: usize,

    /// How many were not made, as Steam took them back.
    taken_back: usize,

    /// What takes it back, or nothing when nothing does.
    pub undo: Changes,
}

impl Stored {
    /// What came of it, in words, for the game that is called `game`.
    pub(super) fn text(&self, game: &str) -> String {
        let done = match self.deed {
            Deed::Stored => "done.stored",
            Deed::Undone => "done.undone",
            Deed::Reset => return say_with("done.reset", &[("game", &game)]),
        };
        // Nothing takes the others back.
        let stay = match self.deed {
            Deed::Stored => self.made - self.undo.len(),
            _ => 0,
        };
        let parts = [
            (done, self.made),
            ("done.stay", stay),
            ("done.taken_back", self.taken_back),
        ];
        let parts: Vec<_> = parts
            .into_iter()
            .filter(|(_, number)| *number > 0)
            .map(|(name, number)| say_number(name, number, &[]))
            .collect();

        parts.join(" ")
    }
}

/// The game that is open.
pub struct GameView {
    pub(super) app: App,
    connection: Connection,

    /// The game with what is to change, or `None` while there is none to show: until Steam gave it,
    /// and after something was stored that could not be read back.
    pub(super) editor: Option<Editor>,

    /// The account the game was read for.
    account: Option<u64>,

    /// When it was read last, in seconds since 1970.
    read_at: u64,

    /// What Steam is being asked for, when it is.
    pub(super) task: Option<Task>,

    /// What went wrong last, until something else is asked for.
    pub(super) error: Option<AgentError>,

    pub(super) page: Page,

    pub(super) filter: AchievementFilter,
    pub(super) search: Entity<InputState>,
    pub(super) achievements: Entity<ListState<AchievementsDelegate>>,

    /// The places of the achievements that are shown, in the order they are.
    pub(super) shown: Vec<usize>,

    /// The places of the achievements that are selected, which says nothing about whether they
    /// are to change.
    pub(super) selected: BTreeSet<usize>,

    /// The place of the achievement that was clicked last, which a click with Shift starts from.
    last_selected: Option<usize>,

    /// What was stored last, until something else is changed.
    pub(super) stored: Option<Stored>,

    /// The hidden achievements whose description the player asked for.
    pub(super) revealed: HashSet<usize>,

    /// The fields statistics are written in, by the place of each. One is made when it is
    /// first shown.
    pub(super) fields: HashMap<usize, StatField>,

    pub(super) stats_scroll: UniformListScrollHandle,
    pub(super) changes_scroll: UniformListScrollHandle,

    _subscriptions: Vec<Subscription>,
}

impl GameView {
    /// Open a game, and ask Steam where the player stands with it.
    pub(crate) fn new(app: App, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let pictures = Pictures::global(cx);
        let connection = Connector::global(cx).connect(Some(app.id));
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(say("achievements.search"))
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
            cx.subscribe_in(&achievements, window, |this, list, event, _, cx| {
                if let ListEvent::Confirm(IndexPath { row, .. }) = event {
                    let with_shift = list.read(cx).delegate().with_shift;

                    this.select(*row, with_shift, cx);
                }
            }),
            cx.observe(&pictures, |_, _, cx| cx.notify()),
            when_spoken(window, cx, |this, window, cx| {
                this.search.update(cx, |search, cx| {
                    search.set_placeholder(say("achievements.search"), window, cx);
                });
            }),
        ];

        let mut this = Self {
            app,
            connection,
            editor: None,
            account: None,
            read_at: 0,
            task: None,
            error: None,
            page: Page::default(),
            filter: AchievementFilter::default(),
            search,
            achievements,
            shown: Vec::new(),
            selected: BTreeSet::new(),
            last_selected: None,
            stored: None,
            revealed: HashSet::new(),
            fields: HashMap::new(),
            stats_scroll: UniformListScrollHandle::new(),
            changes_scroll: UniformListScrollHandle::new(),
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

    /// The account the game was read for, and when that was last, once it was.
    pub(crate) fn read_for(&self) -> Option<(u64, u64)> {
        Some((self.account?, self.read_at))
    }

    /// The game with what is to change, or `None` while there is none to show: until Steam gave it,
    /// and after something was stored that could not be read back.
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

    /// Whether Steam is being asked to change something.
    pub(crate) fn is_changing(&self) -> bool {
        self.task.is_some_and(|task| task != Task::Load)
    }

    /// Whether Steam did all of what it was asked for last.
    pub(crate) fn went_well(&self) -> bool {
        self.error.is_none()
            && self
                .stored
                .as_ref()
                .is_none_or(|stored| stored.taken_back == 0)
    }

    /// How many statistics have something written in their field that is not allowed.
    pub(super) fn mistake_count(&self) -> usize {
        self.fields
            .values()
            .filter(|field| field.error.is_some())
            .count()
    }

    /// Whether the changes can be stored now. A statistic that does not fit is left out.
    pub(super) fn can_store(&self) -> bool {
        self.task.is_none() && self.change_count() > 0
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

        let changes = match (task, &self.editor, &self.stored) {
            (Task::Store, Some(editor), _) => editor.changes(),
            (Task::Undo, _, Some(stored)) => stored.undo.clone(),
            _ => Changes::default(),
        };
        let connection = self.connection.clone();
        let account = self.account.filter(|_| task != Task::Load);

        // The way back stays until it was gone, also while what was stored is still to be read.
        if task != Task::Undo && self.editor.is_some() {
            self.stored = None;
        }

        self.task = Some(task);
        self.error = None;
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            let answer = ask(connection, move |agent: &mut Agent| {
                // What was decided about one account is not done to another that signed in since.
                account.map_or(Ok(()), |account| agent.expect_account(account))?;

                let outcome = match task {
                    Task::Load => Ok(agent.load()?).into(),
                    Task::Store | Task::Undo => agent.store(changes)?,
                    Task::Reset { achievements_too } => agent.reset(achievements_too)?,
                };

                Ok((outcome, agent.account().steam_id))
            })
            .await;

            // When the game was closed meanwhile, there is nobody to tell.
            let _ = this.update(cx, |this, cx| this.finish(task, answer, cx));
        })
        .detach();
    }

    /// Write down what Steam did, and give what is said of it, with the way back from there. Asking
    /// where the player stands does nothing.
    fn conclude(
        &mut self,
        task: Task,
        outcome: &Outcome,
        cx: &mut Context<Self>,
    ) -> Option<Stored> {
        let taken_back = &outcome.taken_back;
        self.edit(|editor| editor.leave_out(taken_back));

        let unread = Editor::new(Game::default());
        let editor = self.editor.as_ref().unwrap_or(&unread);

        let game = editor.game();

        let (deed, changes, undo) = match task {
            Task::Load => return None,
            Task::Store => (
                Deed::Stored,
                Change::made_by(&editor.changes(), game),
                editor.undo(),
            ),
            Task::Undo => {
                let undo = self.stored.as_ref().map_or_default(|it| it.undo.clone());

                // What was not undone can still be.
                (
                    Deed::Undone,
                    Change::made_by(&undo.without(taken_back), game),
                    taken_back.clone(),
                )
            }
            Task::Reset { achievements_too } => (
                Deed::Reset,
                Change::by_reset(game, outcome.game.as_ref().ok(), achievements_too),
                Changes::default(),
            ),
        };
        let stored = Stored {
            deed,
            made: changes.len(),
            taken_back: taken_back.len(),
            undo,
        };

        if let Some(entry) = Entry::new(now(), self.app.id, &self.app.name, deed, changes) {
            Record::add(entry, cx);
        }

        Some(stored)
    }

    /// Take in what Steam answered. What went wrong leaves the changes as they are, to be
    /// put right and stored again.
    fn finish(
        &mut self,
        task: Task,
        answer: Result<(Outcome, u64), AgentError>,
        cx: &mut Context<Self>,
    ) {
        self.task = None;

        match answer {
            Ok((outcome, account)) => {
                let done = self.conclude(task, &outcome, cx);

                // What was stored for another account cannot be undone for this one.
                let before = self.stored.take();
                self.stored = done.or(before.filter(|_| self.account == Some(account)));
                self.account = Some(account);

                match outcome.game {
                    Ok(game) => self.show(game, cx),
                    Err(error) => self.lose_sight(error, cx),
                }

                if task == Task::Load {
                    self.ask_rarity(cx);
                }
            }
            Err(error) => {
                self.error = Some(error);
                cx.notify();
            }
        }
    }

    /// Show nothing, as what was shown is of before something was done, and where the player stands
    /// since could not be read. It is done, so nothing of it is left to store.
    fn lose_sight(&mut self, error: AgentError, cx: &mut Context<Self>) {
        self.editor = None;
        self.error = Some(error);
        self.fields.clear();
        // Who could not say it now will not say it later either.
        self.connection = Connector::global(cx).connect(Some(self.app.id));
        self.refresh(cx);
    }

    /// Ask how many players have each achievement, unless that is known. It is no task: whoever
    /// waits for nothing else goes on meanwhile, and where nobody knows nothing is said.
    fn ask_rarity(&self, cx: &mut Context<Self>) {
        let is_open = |game: &&Game| game.achievements.iter().all(|it| it.rarity.is_none());
        let game = self.editor.as_ref().map(Editor::game).filter(is_open);
        let Some(mut game) = game.cloned() else {
            return;
        };
        let connection = self.connection.clone();

        cx.spawn(async move |this, cx| {
            let answer = ask(connection, move |agent: &mut Agent| {
                game.set_rarity(&agent.percentages(&game)?);

                Ok(game)
            })
            .await;

            // When the game was closed meanwhile, there is nobody to tell.
            let _ = this.update(cx, |this, cx| {
                if let Ok(game) = answer {
                    this.edit(|editor| editor.take_rarity_of(&game));
                    this.refresh(cx);
                }
            });
        })
        .detach();
    }

    /// Show a game with nothing changed.
    fn show(&mut self, mut game: Game, cx: &mut Context<Self>) {
        if let Some(editor) = &self.editor {
            game.take_rarity_of(editor.game());
        }

        if self.editor.is_none() && game.achievements.is_empty() {
            self.page = Page::Stats;
        }

        self.editor = Some(Editor::new(game));
        self.read_at = now().unsigned_abs();
        self.fields.clear();
        self.selected.clear();
        self.refresh(cx);
    }

    /// Show the achievements the filter lets through, as they are now. One that is not shown
    /// any more is not selected either, as nothing is done to what is out of sight.
    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        self.shown = self
            .editor
            .as_ref()
            .map_or_default(|editor| visible_achievements(editor, &self.filter));
        self.selected = self
            .shown
            .iter()
            .copied()
            .filter(|place| self.selected.contains(place))
            .collect();
        cx.notify();
    }

    /// Whether Steam lets the achievement at a place change.
    fn can_change(&self, place: usize) -> bool {
        self.editor
            .as_ref()
            .and_then(|editor| editor.game().achievements.get(place))
            .is_some_and(|achievement| !achievement.protected)
    }

    /// Select the achievement on a row of those that are shown, or let go of it. With
    /// `up_to`, select every one from the row that was clicked last.
    fn select(&mut self, row: usize, up_to: bool, cx: &mut Context<Self>) {
        let place = self.shown.get(row).copied();
        let Some(place) = place.filter(|_| self.task.is_none()) else {
            return;
        };

        let from = self
            .last_selected
            .filter(|_| up_to)
            .and_then(|last| self.shown.iter().position(|it| *it == last));

        if let Some(from) = from {
            let between = &self.shown[from.min(row)..=from.max(row)];
            let free = between.iter().copied().filter(|it| self.can_change(*it));
            let free: Vec<_> = free.collect();

            self.selected.extend(free);
        } else if self.can_change(place) && !self.selected.remove(&place) {
            self.selected.insert(place);
        }

        self.last_selected = Some(place);
        cx.notify();
    }

    /// Of the achievements that are shown, those that can be selected.
    pub(super) fn selectable(&self) -> impl Iterator<Item = usize> + '_ {
        self.shown
            .iter()
            .copied()
            .filter(|place| self.can_change(*place))
    }

    /// Select every achievement that is shown, or let go of all when they are selected.
    pub(super) fn select_shown(&mut self, cx: &mut Context<Self>) {
        let all: BTreeSet<_> = self.selectable().collect();

        self.selected = if self.selected == all {
            BTreeSet::new()
        } else {
            all
        };
        cx.notify();
    }

    /// Of the achievements that are selected, those that would change if all of them were
    /// unlocked, or locked.
    pub(super) fn selected_to(&self, unlocked: bool) -> Vec<usize> {
        let Some(editor) = &self.editor else {
            return Vec::new();
        };

        self.selected
            .iter()
            .copied()
            .filter(|place| editor.is_unlocked(*place) != unlocked)
            .collect()
    }

    /// Change the game, once there is one.
    fn edit(&mut self, change: impl FnOnce(&mut Editor)) {
        self.editor.as_mut().map_or_default(change);
    }

    /// Unlock or lock the achievements that are selected, once stored.
    pub(super) fn change_selected(&mut self, unlocked: bool, cx: &mut Context<Self>) {
        let places = self.selected_to(unlocked);

        self.edit(|editor| {
            // Those that are protected cannot be selected, so none is left out.
            editor.set_all_unlocked(places, unlocked);
        });

        self.selected.clear();
        self.stored = None;
        cx.notify();
    }

    /// Leave an achievement as Steam has it.
    ///
    /// One that no longer changes leaves the list of those that do only when that list is
    /// asked for again, so that a slip can be put right where it was made.
    pub(super) fn revert_achievement(&mut self, place: usize, cx: &mut Context<Self>) {
        self.edit(|editor| editor.revert_achievement(place));
        cx.notify();
    }

    /// Leave a statistic as Steam has it, and its field too.
    pub(super) fn revert_stat(&mut self, place: usize, cx: &mut Context<Self>) {
        self.edit(|editor| editor.revert_stat(place));
        self.fields.remove(&place);
        cx.notify();
    }

    /// Show the description of a hidden achievement.
    pub(super) fn reveal(&mut self, place: usize, cx: &mut Context<Self>) {
        self.revealed.insert(place);
        cx.notify();
    }

    /// Take everything back to where Steam has it.
    pub(super) fn discard(&mut self, cx: &mut Context<Self>) {
        self.edit(Editor::discard);
        self.fields.clear();
        self.error = None;
        self.refresh(cx);
    }

    /// What is shown in place of a game that Steam did not give.
    fn render_failure(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let error = self.error.as_ref().filter(|_| self.task.is_none())?;

        let (icon, explanation) = match error.kind {
            AgentErrorKind::NothingToManage => (
                IconName::Trophy,
                say_with("trouble.nothing.text", &[("game", &self.app.name)]),
            ),
            AgentErrorKind::NotRunning => {
                (IconName::Unplug, say("trouble.not_running.text").to_owned())
            }
            _ => (IconName::TriangleAlert, error_text(error)),
        };

        let failure = notice(
            "game-failure",
            icon,
            error_title(error.kind),
            explanation,
            cx,
        )
        .test_support()
        .when(error.kind != AgentErrorKind::NothingToManage, |this| {
            this.child(
                button("try-game-again")
                    .mt_4()
                    .label(say("try_again"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.start(Task::Load, window, cx);
                    })),
            )
        })
        .into_any_element();

        Some(failure)
    }
}

impl Render for GameView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.editor.is_none()
            && let Some(failure) = self.render_failure(cx)
        {
            return div().id("game").size_full().child(failure);
        }

        let wide = is_wide(window);
        let page = match self.page {
            Page::Achievements => self.render_achievements(window, cx).into_any_element(),
            Page::Stats => self.render_stats(window, cx).into_any_element(),
        };

        div().id("game").size_full().child(
            h_flex()
                .size_full()
                .items_start()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(self.render_tabs(wide, cx))
                        .children(self.render_stored(cx))
                        .child(div().flex_1().min_h_0().child(page)),
                )
                .child(self.render_changes(cx)),
        )
    }
}

#[cfg(test)]
mod tests {
    use samrr_core::{StatChange, StatValue};

    use super::*;

    #[test]
    fn says_what_came_of_storing() {
        let text = |deed, made, undo: i32, taken_back| {
            let stats = (0..undo).map(|value| StatChange {
                id: value.to_string(),
                value: StatValue::Integer(value),
            });
            let undo = Changes {
                stats: stats.collect(),
                ..Changes::default()
            };

            Stored {
                deed,
                made,
                taken_back,
                undo,
            }
            .text("Lantern Keep")
        };

        assert_eq!(text(Deed::Stored, 1, 1, 0), "1 change stored in Steam.");
        assert_eq!(
            text(Deed::Stored, 3, 2, 2),
            "3 changes stored in Steam. 1 cannot be undone. \
             Steam took back 2 changes, which the game does not allow.",
        );
        assert_eq!(
            text(Deed::Undone, 0, 1, 1),
            "Steam took back 1 change, which the game does not allow.",
        );
        assert_eq!(text(Deed::Undone, 2, 0, 0), "2 changes undone in Steam.",);
        assert!(text(Deed::Reset, 4, 0, 0).contains("Lantern Keep"));
    }
}
