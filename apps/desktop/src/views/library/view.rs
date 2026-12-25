//! The library: finding a game, and opening it.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{
    Input, InputEvent, InputState, MoveDown, MoveLeft, MoveRight, MoveUp,
};
use gpui_kit::component::list::{List, ListEvent, ListState};
use gpui_kit::component::{ActiveTheme as _, Icon, IndexPath, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, Entity, EventEmitter, FocusHandle, Focusable as _, ScrollStrategy,
    SharedString, Subscription, TestSupportExt as _, UniformListScrollHandle, Window, div, px,
};
use samrr_agent::{AgentError, AppListing};
use samrr_library::{App, AppFilter, AppKind, filter_apps};

use super::delegate::LibraryDelegate;
use super::delegate::render_row_bones;
use super::grid::{Grid, SIDE, render_grid_bones};
use crate::actions::Reload;
use crate::helpers::{Clickable as _, count, notice};
use crate::services::{Connector, Pictures, Settings, ask};

/// What happens in the library that matters outside of it.
#[derive(Debug, Clone)]
pub(crate) enum LibraryEvent {
    /// A game is to be opened.
    Open(App),

    /// Whether Steam can be talked to changed.
    ConnectionChanged,
}

/// How far the library is.
#[derive(Debug, Default)]
enum Progress {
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

/// The library of the account.
pub struct LibraryView {
    progress: Progress,
    layout: Layout,

    /// How many games are beside each other on the page.
    page_columns: usize,
    pub(super) grid_scroll: UniformListScrollHandle,

    /// Why some apps may be missing, when they may be.
    warning: Option<SharedString>,

    filter: AppFilter,
    search: Entity<InputState>,
    pub(super) list: Entity<ListState<LibraryDelegate>>,

    /// How many of the apps that are looked for have no achievements and no statistics, shown or
    /// not.
    unmanageable: usize,

    /// The number that is searched for, when no app of the library has it.
    wanted: Option<u32>,

    /// The number of the app that Steam is asked about, when one is looked for by its number.
    looking_for: Option<u32>,

    /// Why the app that was looked for by its number was not found.
    not_found: Option<SharedString>,

    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<LibraryEvent> for LibraryView {}

impl LibraryView {
    /// Ask Steam for the library.
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let pictures = Pictures::global(cx);
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search by name or AppID")
                .clean_on_escape()
        });
        let delegate = LibraryDelegate::new(cx.weak_entity(), pictures.clone());
        let list = cx.new(|cx| ListState::new(delegate, window, cx));

        let subscriptions = vec![
            cx.subscribe_in(&search, window, Self::on_search),
            cx.subscribe_in(&list, window, Self::on_list),
            // The rows of the menu are drawn by the list, and those of the page here.
            cx.observe(&pictures, |this, _, cx| {
                this.list.update(cx, |_, cx| cx.notify());
                cx.notify();
            }),
        ];

        let mut this = Self {
            progress: Progress::Loading,
            layout: Layout::Page,
            page_columns: 1,
            grid_scroll: UniformListScrollHandle::new(),
            warning: None,
            filter: AppFilter {
                kinds: Settings::get(cx).kinds.iter().copied().collect(),
                unmanageable: Settings::get(cx).unmanageable,
                ..AppFilter::default()
            },
            search,
            list,
            unmanageable: 0,
            wanted: None,
            looking_for: None,
            not_found: None,
            _subscriptions: subscriptions,
        };

        this.load(window, cx);
        this
    }

    /// The apps that are shown, in the order they are.
    #[must_use]
    pub fn shown<'a>(&self, cx: &'a gpui_kit::App) -> Vec<&'a App> {
        let delegate = self.list.read(cx).delegate();

        delegate
            .shown
            .iter()
            .filter_map(|place| delegate.apps.get(*place))
            .collect()
    }

    /// Why Steam did not give the library, when it did not.
    #[must_use]
    pub fn failure(&self) -> Option<&AgentError> {
        match &self.progress {
            Progress::Failed(error) => Some(error),
            Progress::Loading | Progress::Ready => None,
        }
    }

    /// Why the app that was looked for by its number was not found, when it was not.
    #[must_use]
    pub fn not_found(&self) -> Option<&str> {
        self.not_found.as_deref()
    }

    /// Whether Steam was asked for the library and did not give it yet.
    pub(crate) fn is_loading(&self) -> bool {
        matches!(self.progress, Progress::Loading)
    }

    /// Ask Steam for the library, and show it in place of the one there is.
    pub(crate) fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let connection = Connector::global(cx).connect(None);

        Pictures::global(cx).update(cx, |pictures, _| pictures.retry());
        self.progress = Progress::Loading;
        cx.emit(LibraryEvent::ConnectionChanged);
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            let listing = ask(connection, samrr_agent::Agent::list_apps).await;

            // When the window is gone, there is nobody to show it to.
            let _ = this.update(cx, |this, cx| this.show(listing, cx));
        })
        .detach();
    }

    /// Show what Steam gave.
    fn show(&mut self, listing: Result<AppListing, AgentError>, cx: &mut Context<Self>) {
        match listing {
            Ok(listing) => {
                self.progress = Progress::Ready;
                self.warning = listing.warning.map(Into::into);
                self.list
                    .update(cx, |list, _| list.delegate_mut().apps = listing.apps);
                self.apply_filter(cx);
            }
            Err(error) => self.progress = Progress::Failed(error),
        }

        cx.emit(LibraryEvent::ConnectionChanged);
        cx.notify();
    }

    /// How many apps are shown.
    pub(super) fn shown_count(&self, cx: &gpui_kit::App) -> usize {
        self.list.read(cx).delegate().shown.len()
    }

    /// Mark the app that is open. The library is behind its name from then on, and over the
    /// whole window when there is none.
    pub(crate) fn set_open(&mut self, app_id: Option<u32>, cx: &mut Context<Self>) {
        self.layout = if app_id.is_some() {
            Layout::Menu
        } else {
            Layout::Page
        };
        cx.notify();
        self.list.update(cx, |list, cx| {
            list.delegate_mut().open = app_id;
            cx.notify();
        });
    }

    /// What has the focus while the library is searched.
    pub(crate) fn search_focus(&self, cx: &gpui_kit::App) -> FocusHandle {
        self.search.read(cx).focus_handle(cx)
    }

    /// Search for nothing any more, once what was looked for is found or given up.
    pub(crate) fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        self.filter.query.clear();
        self.apply_filter(cx);
        self.grid_scroll.scroll_to_item(0, ScrollStrategy::Top);
    }

    /// Show the apps the filter lets through.
    fn apply_filter(&mut self, cx: &mut Context<Self>) {
        let filter = &self.filter;
        let number = filter
            .query
            .trim()
            .parse()
            .ok()
            .filter(|app_id| *app_id != 0);

        let every = AppFilter {
            unmanageable: true,
            ..filter.clone()
        };

        (self.unmanageable, self.wanted) = self.list.update(cx, |list, cx| {
            let delegate = list.delegate_mut();
            let every = filter_apps(&delegate.apps, &every);
            let unmanageable = every
                .iter()
                .filter(|place| !delegate.apps[**place].manageable)
                .count();

            delegate.shown = filter_apps(&delegate.apps, filter);
            delegate.went_to = None;
            delegate.searching = !filter.query.trim().is_empty();
            cx.notify();

            let wanted = number.filter(|app_id| delegate.apps.iter().all(|app| app.id != *app_id));

            (unmanageable, wanted)
        });

        self.not_found = None;
        cx.notify();
    }

    /// Search as it is typed, and open the app that is marked on Enter, or the first.
    fn on_search(
        &mut self,
        search: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                self.filter.query = search.read(cx).value().to_string();
                self.apply_filter(cx);
            }
            InputEvent::PressEnter { .. } => {
                let chosen = {
                    let delegate = self.list.read(cx).delegate();
                    delegate.app(delegate.marked().unwrap_or_default()).cloned()
                };

                match (chosen, self.wanted) {
                    (Some(app), _) => cx.emit(LibraryEvent::Open(app)),
                    (None, Some(app_id)) => self.look_for(app_id, window, cx),
                    (None, None) => {}
                }
            }
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    /// Go from the app that is marked to one near it, or to the first when none is.
    fn go(&mut self, way: Way, window: &mut Window, cx: &mut Context<Self>) {
        let Some(last) = self.shown_count(cx).checked_sub(1) else {
            return;
        };

        let columns = self.columns();
        let place = self.list.update(cx, |list, cx| {
            let delegate = list.delegate_mut();
            let place = delegate
                .marked()
                .map_or(0, |place| way.from(place, last, columns));

            delegate.went_to = Some(place);
            list.scroll_to_item(IndexPath::new(place), ScrollStrategy::Nearest, window, cx);
            cx.notify();

            place
        });

        self.grid_scroll
            .scroll_to_item(place / columns, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// How many apps are beside each other.
    fn columns(&self) -> usize {
        match self.layout {
            Layout::Page => self.page_columns,
            Layout::Menu => 1,
        }
    }

    /// Whether the arrow keys to the left and right go from one game to the next. Until one is
    /// marked with the others, they go through what is searched for.
    fn goes_sideways(&self, cx: &gpui_kit::App) -> bool {
        self.layout == Layout::Page && self.list.read(cx).delegate().went_to.is_some()
    }

    /// Open the app on the row that was chosen.
    #[allow(clippy::unused_self)]
    fn on_list(
        // What a list says is told to the view it is in, whether that has to change or not.
        &mut self,
        list: &Entity<ListState<LibraryDelegate>>,
        event: &ListEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let ListEvent::Confirm(index) = event
            && let Some(app) = list.read(cx).delegate().app(index.row).cloned()
        {
            cx.emit(LibraryEvent::Open(app));
        }
    }

    /// Ask Steam about an app that is not in the library, and open it when it is owned.
    fn look_for(&mut self, app_id: u32, window: &mut Window, cx: &mut Context<Self>) {
        if self.looking_for.is_some() {
            return;
        }

        let connection = Connector::global(cx).connect(None);

        self.looking_for = Some(app_id);
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            let app = ask(connection, move |agent| agent.describe_app(app_id)).await;

            // When the window is gone, there is nobody to show it to.
            let _ = this.update(cx, |this, cx| {
                this.looking_for = None;

                match app {
                    Ok(app) => cx.emit(LibraryEvent::Open(app)),
                    Err(error) => this.not_found = Some(error.message.into()),
                }

                this.list.update(cx, |_, cx| cx.notify());
                cx.notify();
            });
        })
        .detach();
    }

    /// Show or leave out the apps of a kind, and remember it.
    fn toggle_kind(&mut self, kind: AppKind, cx: &mut Context<Self>) {
        if !self.filter.kinds.remove(&kind) {
            self.filter.kinds.insert(kind);
        }

        let kinds = AppKind::ALL
            .into_iter()
            .filter(|kind| self.filter.kinds.contains(kind));
        let kinds = kinds.collect();

        Settings::update(cx, |settings| settings.kinds = kinds);
        self.apply_filter(cx);
    }

    /// Show or leave out the apps with no achievements and no statistics, and remember it.
    fn toggle_unmanageable(&mut self, cx: &mut Context<Self>) {
        self.filter.unmanageable = !self.filter.unmanageable;

        let unmanageable = self.filter.unmanageable;
        Settings::update(cx, |settings| settings.unmanageable = unmanageable);
        self.apply_filter(cx);
    }

    /// What stands in for the rows when there are none.
    ///
    /// The list asks for it while it is drawn, so nothing here can look at the list.
    pub(super) fn render_nothing_found(&self, cx: &mut Context<Self>) -> AnyElement {
        let app_id = self.wanted;

        let (title, explanation): (&str, SharedString) = match (app_id, &self.not_found) {
            (_, Some(reason)) => ("Not found", reason.clone()),
            (Some(_), None) => (
                "Not in this list",
                "Steam can still be asked whether the account owns an app with this number.".into(),
            ),
            (None, None) if self.filter.kinds.is_empty() => (
                "Nothing is shown",
                "Choose at least one kind of app to show.".into(),
            ),
            (None, None) if self.unmanageable > 0 => (
                "Nothing with achievements",
                format!(
                    "{} left out, with no achievements and no statistics.",
                    count(self.unmanageable, "app is", "apps are"),
                )
                .into(),
            ),
            (None, None) if self.filter.query.trim().is_empty() => (
                "Nothing here",
                "The account has no apps of the kinds that are shown.".into(),
            ),
            (None, None) => (
                "Not found",
                "No app that is shown has this in its name.".into(),
            ),
        };

        notice(IconName::SearchX, title, explanation, cx)
            .when(app_id.is_none() && self.unmanageable > 0, |this| {
                this.child(
                    Button::new("show-unmanageable")
                        .mt_2()
                        .small()
                        .label(if self.unmanageable == 1 {
                            "Show it"
                        } else {
                            "Show them"
                        })
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_unmanageable(cx))),
                )
            })
            .when_some(
                app_id.filter(|_| self.not_found.is_none()),
                |this, app_id| {
                    this.child(
                        Button::new("look-for")
                            .mt_2()
                            .small()
                            .label(format!("Ask for app {app_id}"))
                            .loading(self.looking_for.is_some())
                            .clickable(self.looking_for.is_none())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.look_for(app_id, window, cx);
                            })),
                    )
                },
            )
            .into_any_element()
    }

    /// The field that searches the library.
    fn render_search(&self, cx: &mut Context<Self>) -> Input {
        Input::new(&self.search)
            .id("search-library")
            .aria_label("Search the library")
            .cleanable(true)
            .prefix(
                Icon::new(IconName::Search)
                    .small()
                    .text_color(cx.theme().muted_foreground),
            )
    }

    /// What is shown: the kinds, and whether those there is nothing to do in are too.
    fn render_kinds(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let kinds = AppKind::ALL.into_iter().map(|kind| {
            let name = kind_name(kind);

            Checkbox::new(name)
                .small()
                .label(name)
                .cursor_pointer()
                .checked(self.filter.kinds.contains(&kind))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_kind(kind, cx)))
        });
        let kinds: Vec<_> = kinds.collect();

        h_flex()
            .flex_none()
            .flex_wrap()
            .gap_x_4()
            .gap_y_2()
            .children(kinds)
            .child(
                Checkbox::new("unmanageable")
                    .small()
                    .label(match self.unmanageable {
                        0 => "Without achievements".to_owned(),
                        number => format!("Without achievements ({number})"),
                    })
                    .tooltip("Also show those with no achievements and no statistics")
                    .cursor_pointer()
                    .checked(self.filter.unmanageable)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_unmanageable(cx))),
            )
    }

    /// Reading the library again.
    fn render_reload(&self, cx: &mut Context<Self>) -> impl IntoElement {
        Button::new("reload-library")
            .ghost()
            .icon(IconName::RefreshCw)
            .tooltip_with_action("Read the library again", &Reload, None)
            .accessibility_label("Read the library again")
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

        match self.layout {
            Layout::Page => header.child(
                h_flex()
                    .gap_5()
                    .px(SIDE)
                    .py_3()
                    .child(
                        self.render_search(cx)
                            .flex_1()
                            .min_w(px(160.))
                            .max_w(px(320.)),
                    )
                    .child(self.render_kinds(cx))
                    .child(div().flex_1())
                    .child(self.render_reload(cx)),
            ),
            Layout::Menu => header.child(
                v_flex()
                    .gap_2()
                    .p_3()
                    .child(
                        h_flex()
                            .gap_1()
                            .child(self.render_search(cx).flex_1())
                            .child(self.render_reload(cx)),
                    )
                    .child(self.render_kinds(cx)),
            ),
        }
    }

    /// How many apps are shown, and what may be missing.
    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let delegate = self.list.read(cx).delegate();
        let (shown, all) = (delegate.shown.len(), delegate.apps.len());
        let is_page = self.layout == Layout::Page;

        let text = if self.is_loading() {
            "Reading the library…".to_owned()
        } else if shown == all {
            count(all, "app", "apps")
        } else {
            format!("{shown} of {}", count(all, "app", "apps"))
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
            .child(div().id("library-count").test_support().child(text))
            .when_some(self.warning.clone(), |this, warning| {
                this.child(
                    h_flex()
                        .id("library-warning")
                        .test_support()
                        .gap_1()
                        .text_color(cx.theme().warning)
                        .child(Icon::new(IconName::TriangleAlert).xsmall())
                        .child("Some may be missing")
                        .tooltip(move |window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(warning.clone())
                                .build(window, cx)
                        }),
                )
            })
            .when(is_page, |this| {
                this.child(div().flex_1())
                    .child("Steam shows you playing a game while it is open here")
            })
    }

    /// The games, or what stands in for them.
    fn render_content(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let is_coming = self.is_loading() && self.shown_count(cx) == 0;

        if self.layout == Layout::Menu {
            return if is_coming {
                render_row_bones().into_any_element()
            } else {
                List::new(&self.list).into_any_element()
            };
        }

        let grid = Grid::new(window.viewport_size().width);
        self.page_columns = grid.columns;

        if self.shown_count(cx) > 0 {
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
                if this.goes_sideways(cx) {
                    this.go(Way::Right, window, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveLeft, window, cx| {
                if this.goes_sideways(cx) {
                    this.go(Way::Left, window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(self.render_header(cx))
            .child(div().flex_1().min_h_0().child(content))
            .child(self.render_footer(cx))
    }
}

/// What a kind of app is called in the plural.
fn kind_name(kind: AppKind) -> &'static str {
    match kind {
        AppKind::Game => "Games",
        AppKind::Demo => "Demos",
        AppKind::Mod => "Mods",
        AppKind::Software => "Software",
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
        assert_eq!(from(Way::Up, 4), 1);
        assert_eq!(from(Way::Up, 2), 2);
        assert_eq!(from(Way::Right, 2), 3);
        assert_eq!(from(Way::Right, 6), 6);
        assert_eq!(from(Way::Left, 0), 0);
    }
}
