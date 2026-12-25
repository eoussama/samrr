//! The library: finding a game, and opening it.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::list::{List, ListEvent, ListState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, EventEmitter, Focusable as _, SharedString, Subscription,
    TestSupportExt as _, Window, div, px,
};
use samrr_agent::{AgentError, AppListing};
use samrr_library::{App, AppFilter, AppKind, filter_apps};

use super::delegate::LibraryDelegate;
use crate::helpers::{count, notice};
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

/// The library of the account.
pub struct LibraryView {
    progress: Progress,

    /// Why some apps may be missing, when they may be.
    warning: Option<SharedString>,

    filter: AppFilter,
    search: Entity<InputState>,
    list: Entity<ListState<LibraryDelegate>>,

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
            // The rows are drawn by the list, so it is the one to draw again.
            cx.observe(&pictures, |this, _, cx| {
                this.list.update(cx, |_, cx| cx.notify());
            }),
        ];

        let mut this = Self {
            progress: Progress::Loading,
            warning: None,
            filter: AppFilter {
                kinds: Settings::get(cx).kinds.iter().copied().collect(),
                ..AppFilter::default()
            },
            search,
            list,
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

    /// Mark the app that is open on the other side.
    pub(crate) fn set_open(&mut self, app_id: Option<u32>, cx: &mut Context<Self>) {
        self.list.update(cx, |list, cx| {
            list.delegate_mut().open = app_id;
            cx.notify();
        });
    }

    /// Go to the field that searches the library.
    pub(crate) fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.read(cx).focus_handle(cx).focus(window, cx);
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

        self.wanted = self.list.update(cx, |list, cx| {
            let delegate = list.delegate_mut();
            delegate.shown = filter_apps(&delegate.apps, filter);
            cx.notify();

            number.filter(|app_id| delegate.apps.iter().all(|app| app.id != *app_id))
        });

        self.not_found = None;
        cx.notify();
    }

    /// Search as it is typed, and open the first app that is found on Enter.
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
                let first = self.list.read(cx).delegate().app(0).cloned();

                match (first, self.wanted) {
                    (Some(app), _) => cx.emit(LibraryEvent::Open(app)),
                    (None, Some(app_id)) => self.look_for(app_id, window, cx),
                    (None, None) => {}
                }
            }
            InputEvent::Focus | InputEvent::Blur => {}
        }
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
            .when_some(
                app_id.filter(|_| self.not_found.is_none()),
                |this, app_id| {
                    this.child(
                        Button::new("look-for")
                            .mt_2()
                            .small()
                            .label(format!("Ask for app {app_id}"))
                            .loading(self.looking_for.is_some())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.look_for(app_id, window, cx);
                            })),
                    )
                },
            )
            .into_any_element()
    }

    /// The field that searches, and what else can be done to the list.
    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let kinds = self.filter.kinds.clone();
        let library = cx.entity();

        h_flex()
            .gap_1()
            .px_3()
            .py_2()
            .child(
                Input::new(&self.search)
                    .id("search-library")
                    .aria_label("Search the library")
                    .small()
                    .flex_1()
                    .cleanable(true)
                    .prefix(
                        Icon::new(IconName::Search)
                            .small()
                            .text_color(cx.theme().muted_foreground),
                    ),
            )
            .child(
                Button::new("kinds")
                    .ghost()
                    .small()
                    .icon(IconName::ListFilter)
                    .tooltip("Choose what is shown")
                    .accessibility_label("Choose what is shown")
                    .dropdown_menu(move |menu, _, _| {
                        AppKind::ALL.into_iter().fold(menu, |menu, kind| {
                            let library = library.clone();

                            menu.item(
                                PopupMenuItem::new(kind_name(kind))
                                    .checked(kinds.contains(&kind))
                                    .on_click(move |_, _, cx| {
                                        library.update(cx, |library, cx| {
                                            library.toggle_kind(kind, cx);
                                        });
                                    }),
                            )
                        })
                    }),
            )
            .child(
                Button::new("reload-library")
                    .ghost()
                    .small()
                    .icon(IconName::RefreshCw)
                    .tooltip("Read the library again")
                    .accessibility_label("Read the library again")
                    .loading(self.is_loading())
                    .disabled(self.is_loading())
                    .on_click(cx.listener(|this, _, window, cx| this.load(window, cx))),
            )
    }

    /// How many apps are shown, and what may be missing.
    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let delegate = self.list.read(cx).delegate();
        let (shown, all) = (delegate.shown.len(), delegate.apps.len());

        let text = if self.is_loading() {
            "Reading the library…".to_owned()
        } else if shown == all {
            count(all, "app", "apps")
        } else {
            format!("{shown} of {}", count(all, "app", "apps"))
        };

        h_flex()
            .h(px(28.))
            .px_3()
            .gap_2()
            .border_t_1()
            .border_color(cx.theme().sidebar_border)
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(div().id("library-count").test_support().child(text))
            .when_some(self.warning.clone(), |this, warning| {
                this.child(
                    h_flex()
                        .id("library-warning")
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
    }
}

impl Render for LibraryView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("library")
            .size_full()
            .bg(cx.theme().sidebar)
            .child(self.render_header(cx))
            .child(div().flex_1().min_h_0().pl_1().child(List::new(&self.list)))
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
