//! The library: finding a game, and opening it.

use std::collections::HashMap;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{InputEvent, InputState, MoveDown, MoveLeft, MoveRight, MoveUp};
use gpui_kit::component::list::{List, ListEvent, ListState};
use gpui_kit::component::{ActiveTheme as _, Icon, IndexPath, Sizable as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, Entity, EventEmitter, FocusHandle, Focusable as _, ScrollStrategy,
    SharedString, Subscription, TestSupportExt as _, UniformListScrollHandle, Window, div, px,
};
use samrr_agent::{AgentError, AppListing};
use samrr_library::{App, AppFilter, AppKind, AppOrder, Found, Progress, find_apps};

use super::delegate::{LibraryDelegate, render_row_bones};
use super::grid::{Grid, SIDE, render_grid_bones};
use crate::actions::Reload;
use crate::helpers::{
    Clickable as _, at_length, button, choice_button, error_text, error_title, notice,
    search_field, spoken,
};
use crate::language::{h_flex, is_from_the_right, say, say_number, say_with};
use crate::services::{Connector, Pictures, Settings, ask, when_spoken};

/// The orders the games can be in, as they are offered.
const ORDERS: [(AppOrder, &str); 4] = [
    (AppOrder::Name, "sort.name"),
    (AppOrder::LastPlayed, "sort.last_played"),
    (AppOrder::Played, "sort.played"),
    (AppOrder::Progress, "sort.progress"),
];

/// Tells that an app is to be opened.
#[derive(Debug, Clone)]
pub(crate) struct OpenApp(pub App);

/// How far the library is.
#[derive(Debug, Default)]
enum Stage {
    /// Steam was asked for it.
    #[default]
    Loading,

    /// Steam gave it.
    Ready,

    /// Steam did not give it.
    Failed(AgentError),
}

/// Where the library is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    /// Over the whole window, while no game is open.
    Page,

    /// Behind the name of the game that is open.
    Menu,
}

/// Where an arrow key goes.
#[derive(Debug, Clone, Copy)]
enum Way {
    Up,
    Down,
    Left,
    Right,
}

impl Way {
    /// The way of the key to the `right`, or of the one to the left. A row that begins at the right
    /// is gone through the other way around.
    fn to_the_side(right: bool) -> Self {
        if right == is_from_the_right() {
            Self::Left
        } else {
            Self::Right
        }
    }

    /// The place this way from another, of those up to `last` with some beside each other.
    /// Where there is none, it is the one it was.
    fn from(self, place: usize, last: usize, columns: usize) -> usize {
        match self {
            Self::Up => place.checked_sub(columns).unwrap_or(place),
            // The last row may not reach as far as the one above it.
            Self::Down if place / columns < last / columns => (place + columns).min(last),
            Self::Down => place,
            Self::Left => place.saturating_sub(1),
            Self::Right => (place + 1).min(last),
        }
    }
}

/// How many achievements are unlocked in a game that was open.
#[derive(Debug, Clone, Copy)]
struct Learned {
    progress: Progress,

    /// The account that is so.
    account: u64,

    /// When Steam said so, in seconds since 1970.
    at: u64,
}

/// The library of the account.
pub struct LibraryView {
    stage: Stage,

    /// Every app of the library.
    apps: Vec<App>,

    /// How many achievements are unlocked in the games that were open.
    learned: HashMap<u32, Learned>,

    /// The account it is of, once Steam gave it.
    account: Option<u64>,

    /// What is searched for.
    query: String,

    /// Those of the apps that are shown.
    pub(super) found: Found,

    /// The app that is open.
    pub(super) open: Option<u32>,

    /// The place among those shown that the arrow keys went to, when they were used.
    went_to: Option<usize>,

    /// The app that was at that place of the page when a game was opened from it.
    left_at: Option<u32>,

    pub(super) grid_scroll: UniformListScrollHandle,

    /// Why some apps may be missing, when they may be.
    warning: Option<SharedString>,

    /// The field that searches the page, which stays as it is while a game is open.
    page_search: Entity<InputState>,

    /// The one behind the name of the game that is open, which is empty each time.
    menu_search: Entity<InputState>,

    list: Entity<ListState<LibraryDelegate>>,

    /// Whether Steam is asked about an app that is looked for by its number.
    is_asking: bool,

    /// Why the app that was looked for by its number was not found.
    not_found: Option<AgentError>,

    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<OpenApp> for LibraryView {}

impl LibraryView {
    /// Ask Steam for the library.
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let pictures = Pictures::global(cx);
        let [page_search, menu_search] = [(); 2].map(|()| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(say("library.search"))
                    .clean_on_escape()
            })
        });
        let delegate = LibraryDelegate::new(cx.weak_entity());
        let list = cx.new(|cx| ListState::new(delegate, window, cx));

        let subscriptions = vec![
            cx.subscribe_in(&page_search, window, Self::on_search),
            cx.subscribe_in(&menu_search, window, Self::on_search),
            cx.subscribe(&list, |this, _, event, cx| {
                if let ListEvent::Confirm(index) = event {
                    this.open(index.row, cx);
                }
            }),
            cx.observe(&pictures, |_, _, cx| cx.notify()),
            when_spoken(window, cx, |this, window, cx| {
                for search in [&this.page_search, &this.menu_search] {
                    search.update(cx, |search, cx| {
                        search.set_placeholder(say("library.search"), window, cx);
                    });
                }
            }),
        ];

        let mut this = Self {
            stage: Stage::Loading,
            apps: Vec::new(),
            learned: HashMap::new(),
            account: None,
            query: String::new(),
            found: Found::default(),
            open: None,
            went_to: None,
            left_at: None,
            grid_scroll: UniformListScrollHandle::new(),
            warning: None,
            page_search,
            menu_search,
            list,
            is_asking: false,
            not_found: None,
            _subscriptions: subscriptions,
        };

        this.load(window, cx);
        this
    }

    /// The apps that are shown, in the order they are.
    #[must_use]
    pub fn shown(&self) -> Vec<&App> {
        (0..self.found.places.len())
            .filter_map(|place| self.app(place))
            .collect()
    }

    /// The app at a place among those that are shown.
    pub(super) fn app(&self, place: usize) -> Option<&App> {
        self.apps.get(*self.found.places.get(place)?)
    }

    /// The place of the app that Enter opens, when it is to be seen: the one the arrow keys went
    /// to, or the first that was found. Where nothing was, there is no app at it.
    pub(super) fn marked(&self) -> Option<usize> {
        self.went_to
            .or((!self.query.trim().is_empty()).then_some(0))
    }

    /// Open the app at a place among those that are shown, and tell whether there is one.
    pub(super) fn open(&self, place: usize, cx: &mut Context<Self>) -> bool {
        let app = self.app(place).cloned();
        let is_there = app.is_some();

        if let Some(app) = app {
            cx.emit(OpenApp(app));
        }

        is_there
    }

    /// Why Steam did not give the library, when it did not.
    #[must_use]
    pub fn failure(&self) -> Option<&AgentError> {
        match &self.stage {
            Stage::Failed(error) => Some(error),
            Stage::Loading | Stage::Ready => None,
        }
    }

    /// Whether there are apps to show, from this time or an earlier one.
    pub(crate) fn has_apps(&self) -> bool {
        !self.apps.is_empty()
    }

    /// Why the app that was looked for by its number was not found, when it was not.
    #[must_use]
    pub fn not_found(&self) -> Option<&AgentError> {
        self.not_found.as_ref()
    }

    /// Whether Steam was asked for the library and did not give it yet.
    #[must_use]
    pub fn is_loading(&self) -> bool {
        matches!(self.stage, Stage::Loading)
    }

    /// Whether Steam was asked about an app that is not in the library and did not answer yet.
    #[must_use]
    pub fn is_asking(&self) -> bool {
        self.is_asking
    }

    /// Ask Steam for the library, and show it in place of the one there is.
    pub(crate) fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let connection = Connector::global(cx).connect(None);

        Pictures::global(cx).update(cx, |pictures, _| pictures.retry());
        self.stage = Stage::Loading;
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            let listing = ask(connection, |agent| {
                Ok((agent.list_apps()?, agent.account().steam_id))
            })
            .await;

            // When the window is gone, there is nobody to show it to.
            let _ = this.update(cx, |this, cx| this.show(listing, cx));
        })
        .detach();
    }

    /// Show what Steam gave.
    fn show(&mut self, listing: Result<(AppListing, u64), AgentError>, cx: &mut Context<Self>) {
        match listing {
            Ok((listing, account)) => {
                self.account = Some(account);
                self.stage = Stage::Ready;
                self.warning = listing.warning.map(Into::into);
                self.apps = listing.apps;
                self.apply_learned();
                self.find(cx);
            }
            Err(error) => self.stage = Stage::Failed(error),
        }

        cx.notify();
    }

    /// Mark the app that is open. The library is behind its name from then on, and over the
    /// whole window when there is none, the way it was left.
    pub(crate) fn set_open(
        &mut self,
        app_id: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.layout() == Layout::Page {
            self.left_at = self.went_to.and_then(|place| Some(self.app(place)?.id));
        }

        self.open = app_id;
        self.clear_menu(window, cx);

        if self.layout() == Layout::Page {
            let left_at = self.left_at;

            self.went_to = self.shown().iter().position(|app| Some(app.id) == left_at);
        }
    }

    /// Where the library is.
    fn layout(&self) -> Layout {
        if self.open.is_some() {
            Layout::Menu
        } else {
            Layout::Page
        }
    }

    /// The field that searches the library where it is.
    fn search(&self) -> &Entity<InputState> {
        match self.layout() {
            Layout::Page => &self.page_search,
            Layout::Menu => &self.menu_search,
        }
    }

    /// What has the focus while the library is searched.
    pub(crate) fn search_focus(&self, cx: &gpui_kit::App) -> FocusHandle {
        self.search().read(cx).focus_handle(cx)
    }

    /// Search for nothing any more behind the name of a game, once what was looked for there is
    /// found or given up.
    pub(crate) fn clear_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu_search
            .update(cx, |search, cx| search.set_value("", window, cx));
        self.search_again(cx);
    }

    /// Search for what is in the field.
    fn search_again(&mut self, cx: &mut Context<Self>) {
        self.query = self.search().read(cx).value().to_string();
        self.find(cx);
    }

    /// Find the apps that are searched for, of those that are to be shown.
    fn find(&mut self, cx: &mut Context<Self>) {
        self.found = find_apps(
            &self.apps,
            &AppFilter {
                query: self.query.clone(),
                ..Settings::get(cx).filter.clone()
            },
        );
        self.went_to = None;
        self.not_found = None;
        cx.notify();
    }

    /// Search as it is typed, and open the app that is marked on Enter, or the first.
    fn on_search(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let InputEvent::PressEnter { .. } = event {
            let is_there = self.open(self.marked().unwrap_or_default(), cx);

            if let Some(app_id) = self.found.unknown.filter(|_| !is_there) {
                self.look_for(app_id, window, cx);
            }
        } else if let InputEvent::Change = event {
            self.search_again(cx);

            // The first is the one that Enter opens, so it is in sight.
            self.grid_scroll.scroll_to_item(0, ScrollStrategy::Top);
            self.list.update(cx, |list, cx| {
                list.scroll_to_item(IndexPath::new(0), ScrollStrategy::Top, window, cx);
            });
        }
    }

    /// Go from the app that is marked to one near it, or to the first when none is.
    fn go(&mut self, way: Way, window: &mut Window, cx: &mut Context<Self>) {
        let Some(last) = self.found.places.len().checked_sub(1) else {
            return;
        };

        let columns = self.columns(window);
        let place = self
            .marked()
            .map_or(0, |place| way.from(place, last, columns));

        self.went_to = Some(place);
        self.list.update(cx, |list, cx| {
            list.scroll_to_item(IndexPath::new(place), ScrollStrategy::Nearest, window, cx);
        });
        if self.layout() == Layout::Page {
            self.grid_scroll
                .scroll_to_item(place / columns, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    /// How many apps are beside each other.
    fn columns(&self, window: &Window) -> usize {
        match self.layout() {
            Layout::Page => Grid::new(window.viewport_size().width).columns,
            Layout::Menu => 1,
        }
    }

    /// Whether the arrow keys to the left and right go from one game to the next. Until one is
    /// marked with the others, they go through what is searched for.
    fn goes_sideways(&self) -> bool {
        self.layout() == Layout::Page && self.went_to.is_some()
    }

    /// Ask Steam about an app that is not in the library, and open it when it is owned.
    fn look_for(&mut self, app_id: u32, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_asking {
            return;
        }

        let connection = Connector::global(cx).connect(None);

        self.is_asking = true;
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            let app = ask(connection, move |agent| agent.describe_app(app_id)).await;

            // When the window is gone, there is nobody to show it to.
            let _ = this.update(cx, |this, cx| {
                this.is_asking = false;

                // Something else is searched for by now, or was opened.
                if this.found.unknown == Some(app_id) {
                    match app {
                        Ok(app) => cx.emit(OpenApp(app)),
                        Err(error) => this.not_found = Some(error),
                    }
                }

                cx.notify();
            });
        })
        .detach();
    }

    /// Show or leave out the apps of a kind, and remember it.
    fn toggle_kind(&mut self, kind: AppKind, cx: &mut Context<Self>) {
        Settings::update(cx, |settings| {
            if !settings.filter.kinds.remove(&kind) {
                settings.filter.kinds.insert(kind);
            }
        });
        self.find(cx);
    }

    /// Show or leave out the apps with no achievements and no statistics, and remember it.
    fn toggle_unmanageable(&mut self, cx: &mut Context<Self>) {
        Settings::update(cx, |settings| {
            settings.filter.unmanageable = !settings.filter.unmanageable;
        });
        self.find(cx);
    }

    /// Show the apps in another order, and remember it.
    fn sort(&mut self, order: AppOrder, cx: &mut Context<Self>) {
        Settings::update(cx, |settings| settings.filter.order = order);
        self.find(cx);
        self.grid_scroll.scroll_to_item(0, ScrollStrategy::Top);
    }

    /// Show an app before all others or no more, and remember it.
    pub(super) fn toggle_pin(&mut self, app_id: u32, cx: &mut Context<Self>) {
        Settings::update(cx, |settings| {
            if !settings.filter.pinned.remove(&app_id) {
                settings.filter.pinned.insert(app_id);
            }
        });
        self.find(cx);
    }

    /// Take in how many achievements of an app an account had unlocked at a time. Steam says so of a
    /// game that is open, and writes it down for its own library only later.
    pub(crate) fn learn(
        &mut self,
        app_id: u32,
        progress: Progress,
        account: u64,
        at: u64,
        cx: &mut Context<Self>,
    ) {
        let learned = Learned {
            progress,
            account,
            at,
        };

        self.learned.insert(app_id, learned);
        self.apply_learned();
        self.find(cx);
    }

    /// Put what was learned of games that were open in place of what the files say, where that is
    /// older. What was learned of another account is not true of this one.
    fn apply_learned(&mut self) {
        let account = self.account;
        self.learned
            .retain(|_, learned| Some(learned.account) == account);

        for app in &mut self.apps {
            let activity = &mut app.activity;
            let learned = self
                .learned
                .get(&app.id)
                .filter(|learned| activity.progress_at.is_none_or(|at| at <= learned.at));

            activity.progress = learned.map(|it| it.progress).or(activity.progress);
        }
    }

    /// What stands in for the games when there are none to show.
    pub(super) fn render_nothing_found(&self, cx: &mut Context<Self>) -> AnyElement {
        let app_id = self.found.unknown;
        let unmanageable = self.found.unmanageable;

        if let Some(error) = self.failure().filter(|_| !self.has_apps()) {
            return notice(
                "library-failure",
                IconName::Unplug,
                error_title(error.kind),
                error_text(error),
                cx,
            )
            .test_support()
            .into_any_element();
        }

        let (title, explanation): (&str, SharedString) = match (app_id, &self.not_found) {
            (_, Some(error)) => (say("nothing.not_found"), error_text(error).into()),
            (Some(_), None) => (say("nothing.unknown"), say("nothing.unknown.text").into()),
            (None, None) if Settings::get(cx).filter.kinds.is_empty() => {
                (say("nothing.no_kind"), say("nothing.no_kind.text").into())
            }
            (None, None) if unmanageable > 0 => (
                say("nothing.unmanageable"),
                say_number("nothing.unmanageable.text", unmanageable, &[]).into(),
            ),
            (None, None) if self.query.trim().is_empty() => {
                (say("nothing.empty"), say("nothing.empty.text").into())
            }
            (None, None) => (
                say("nothing.not_found"),
                say("nothing.not_found.text").into(),
            ),
        };

        notice("no-app", IconName::SearchX, title, explanation, cx)
            .test_support()
            .when(app_id.is_none() && unmanageable > 0, |this| {
                this.child(
                    button("show-unmanageable")
                        .mt_2()
                        .small()
                        .label(say_number("nothing.unmanageable.show", unmanageable, &[]))
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_unmanageable(cx))),
                )
            })
            .when_some(
                app_id.filter(|_| self.not_found.is_none()),
                |this, app_id| {
                    this.child(
                        button("look-for")
                            .mt_2()
                            .small()
                            .label(say_with("nothing.ask", &[("number", &app_id)]))
                            .loading(self.is_asking)
                            .clickable(!self.is_asking)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.look_for(app_id, window, cx);
                            })),
                    )
                },
            )
            .into_any_element()
    }

    /// What is shown: the kinds, and whether those there is nothing to do in are too.
    fn render_kinds(&self, cx: &mut Context<Self>) -> Div {
        let settings = Settings::get(cx).clone();
        let kinds = AppKind::ALL.into_iter().map(|kind| {
            let name = kind_name(kind);

            Checkbox::new(name)
                .small()
                .label(say(name))
                .cursor_pointer()
                .checked(settings.filter.kinds.contains(&kind))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_kind(kind, cx)))
        });
        let kinds: Vec<_> = kinds.collect();

        h_flex()
            .min_w_0()
            .flex_wrap()
            .gap_x_4()
            .gap_y_2()
            .children(kinds)
            .child(
                Checkbox::new("unmanageable")
                    .small()
                    .label(match self.found.unmanageable {
                        0 => say("kind.without").to_owned(),
                        number => say_with("kind.without.number", &[("number", &number)]),
                    })
                    .tooltip(say("kind.without.about"))
                    .cursor_pointer()
                    .checked(settings.filter.unmanageable)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_unmanageable(cx))),
            )
    }

    /// Reading the library again.
    fn render_reload(&self, cx: &mut Context<Self>) -> impl IntoElement {
        button("reload-library")
            .ghost()
            .icon(IconName::RefreshCw)
            .tooltip_with_action(say("library.reload"), &Reload, None)
            .loading(self.is_loading())
            .clickable(!self.is_loading())
            .on_click(cx.listener(|this, _, window, cx| this.load(window, cx)))
    }

    /// What finds a game, in one line where there is room for it.
    fn render_header(&self, cx: &mut Context<Self>) -> Div {
        let header = div()
            .flex_none()
            .border_b_1()
            .border_color(cx.theme().border);
        let search = search_field(
            self.search(),
            "search-library",
            say("library.search.about"),
            cx,
        );

        match self.layout() {
            Layout::Page => header.child(
                h_flex()
                    .gap_5()
                    .px(SIDE)
                    .py_3()
                    .child(search.w(px(258.)).min_w(px(190.)))
                    .child(self.render_kinds(cx).flex_1())
                    .child(
                        h_flex()
                            .flex_none()
                            .gap_1()
                            .child(choice_button(
                                "library-order",
                                say("sort.about"),
                                &ORDERS,
                                Settings::get(cx).filter.order,
                                Self::sort,
                                cx,
                            ))
                            .child(self.render_reload(cx)),
                    ),
            ),
            Layout::Menu => header.child(
                v_flex()
                    .gap_2()
                    .p_3()
                    .child(
                        h_flex()
                            .gap_1()
                            .child(search.flex_1())
                            .child(self.render_reload(cx)),
                    )
                    .child(self.render_kinds(cx)),
            ),
        }
    }

    /// How many apps are shown, and what may be missing.
    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (shown, all) = (self.found.places.len(), self.apps.len());
        let is_page = self.layout() == Layout::Page;

        let warning = match self.failure() {
            Some(error) => Some((say("library.not_again"), error_text(error).into())),
            None => self.warning.as_deref().map(|warning| {
                let why = at_length(warning, "library.missing.text");

                (say("library.missing"), SharedString::from(why))
            }),
        };

        let text = if self.is_loading() {
            say("library.reading").to_owned()
        } else if shown == all {
            say_number("library.count", all, &[])
        } else {
            let all = say_number("library.count", all, &[]);

            say_with("library.shown", &[("shown", &shown), ("all", &all)])
        };

        h_flex()
            .flex_none()
            .h(px(30.))
            .px(if is_page { SIDE } else { px(12.) })
            .gap_2()
            .border_t_1()
            .border_color(cx.theme().border)
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(spoken("library-count", text))
            .when_some(warning, |this, (text, warning)| {
                this.child(
                    h_flex()
                        .id("library-warning")
                        .test_support()
                        .gap_1()
                        .text_color(cx.theme().warning)
                        .child(Icon::new(IconName::TriangleAlert).xsmall())
                        .child(text)
                        .tooltip(move |window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(warning.clone())
                                .build(window, cx)
                        }),
                )
            })
            .when(is_page, |this| {
                let text = say("library.playing");

                this.child(div().flex_1())
                    .child(spoken("playing-note", text))
            })
    }

    /// The games, or what stands in for them.
    fn render_content(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let is_empty = self.found.places.is_empty();
        let is_coming = self.is_loading() && is_empty;

        if self.layout() == Layout::Menu {
            return if is_coming {
                render_row_bones(cx).into_any_element()
            } else {
                List::new(&self.list).into_any_element()
            };
        }

        let grid = Grid::new(window.viewport_size().width);

        if !is_empty {
            self.render_grid(grid, cx).into_any_element()
        } else if is_coming {
            render_grid_bones(grid, window.viewport_size().height).into_any_element()
        } else {
            self.render_nothing_found(cx)
        }
    }
}

impl Render for LibraryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = self.render_content(window, cx);

        v_flex()
            .id("library")
            .size_full()
            // The arrow keys go through the games while the field that searches has the focus.
            .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                this.go(Way::Down, window, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                this.go(Way::Up, window, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &MoveRight, window, cx| {
                if this.goes_sideways() {
                    this.go(Way::to_the_side(true), window, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveLeft, window, cx| {
                if this.goes_sideways() {
                    this.go(Way::to_the_side(false), window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(self.render_header(cx))
            .child(div().flex_1().min_h_0().child(content))
            .child(self.render_footer(cx))
    }
}

/// The text that says what a kind of app is called in the plural.
fn kind_name(kind: AppKind) -> &'static str {
    match kind {
        AppKind::Game => "kind.game",
        AppKind::Demo => "kind.demo",
        AppKind::Mod => "kind.mod",
        AppKind::Software => "kind.software",
    }
}

#[cfg(test)]
mod tests {
    use super::Way;

    #[test]
    fn the_arrow_keys_stay_among_the_games() {
        // Seven games, three beside each other: the last one is alone in its row.
        let from = |way: Way, place| way.from(place, 6, 3);

        assert_eq!(from(Way::Down, 1), 4);
        assert_eq!(from(Way::Down, 5), 6);
        assert_eq!(from(Way::Down, 6), 6);
        // With one more beside it, it is not the last that is left, and there is no row under it.
        assert_eq!(Way::Down.from(6, 7, 3), 6);
        assert_eq!(from(Way::Up, 4), 1);
        assert_eq!(from(Way::Up, 2), 2);
        assert_eq!(from(Way::Right, 2), 3);
        assert_eq!(from(Way::Right, 6), 6);
        assert_eq!(from(Way::Left, 0), 0);
    }
}
