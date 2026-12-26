//! Everything in the window.

use gpui_kit::assets::IconName;
use gpui_kit::base::LogicalStyledExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::notification::NotificationType;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, StyledExt as _, TitleBar, WindowExt as _, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    Action, Context, Div, Entity, MouseButton, NavigationDirection, Pixels, SharedString,
    Subscription, TestSupportExt as _, Window, div, px,
};
use samrr_agent::{AgentError, AgentErrorKind};
use samrr_library::App;
use samrr_storage::StorageError;

use super::disclaimer::show_disclaimer;
use super::game::{GameView, is_wide};
use super::history::open_history;
use super::library::{LibraryView, OpenApp};
use super::settings::open_settings;
use crate::actions::{
    GoBack, OpenSettings, Quit, Reload, SearchAchievements, SearchLibrary, StoreChanges,
};
use crate::helpers::{
    app_picture, bone, button, difference_mark, error_text, error_title, logo, notice, passing,
    spoken,
};
use crate::language::{h_flex, is_from_the_right, say, say_with};
use crate::services::{DecodedPictures, Files, Settings, Updates, apply_appearance};

/// How high the bar at the top of the window is.
pub(crate) const BAR_HEIGHT: Pixels = px(46.);

/// Whether the bar says whose window it is. On a Mac the menu at the top of the screen does.
const HAS_NAME: bool = !cfg!(target_os = "macos");

/// Where a newer Samrr is to be had.
pub(super) const DOWNLOAD: &str = "https://to.ouss.es/samrr/download";

/// The address that opens Steam.
const OPEN_STEAM: &str = "steam://open/main";

/// Where the game that is open is left for.
#[derive(Debug, Clone)]
enum Way {
    /// The library.
    ToLibrary,

    /// Another game.
    ToGame(App),

    /// Out of the window.
    Out,
}

/// What leaving the game waits for. The program goes with its window, and with it whoever is at
/// that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hold {
    /// Steam, which is being asked to change something.
    Steam,

    /// The files of Samrr, which are being moved.
    Files,
}

/// Everything in the window: the library, and the game that is open.
pub struct MainView {
    library: Entity<LibraryView>,
    game: Option<Entity<GameView>>,

    /// Whether another game is being chosen while one is open.
    switching: bool,

    /// Where to go once something is over, when that waits for it.
    waiting: Option<(Way, Hold)>,

    /// Tells when something of the game that is open changed, for as long as it is.
    watching: Option<Subscription>,

    _subscriptions: Vec<Subscription>,
}

impl MainView {
    /// Show the library, with no game open.
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let library = cx.new(|cx| LibraryView::new(window, cx));

        let subscriptions = vec![
            cx.subscribe_in(&library, window, Self::on_open),
            cx.observe_in(&Files::global(cx), window, |this, files, window, cx| {
                let wrong = files.read(cx).error_text();
                let went_well = wrong.is_none();

                // The settings say it themselves while they are open.
                if let Some(wrong) = wrong.filter(|_| !window.has_active_dialog(cx)) {
                    window.push_notification(passing(NotificationType::Error, wrong), cx);
                }

                this.go_on(Hold::Files, went_well, window, cx);
            }),
            cx.observe_window_appearance(window, |_, window, cx| apply_appearance(window, cx)),
            cx.observe_window_bounds(window, |_, _, cx| {
                DecodedPictures::global(cx).update(cx, DecodedPictures::wait_for_rest);
            }),
        ];

        let this = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            // A window whose view is gone has nothing left to ask about.
            this.update(cx, |this, cx| this.may_close(window, cx))
                .unwrap_or(true)
        });

        listen_to_keys(window, cx);
        library.read(cx).search_focus(cx).focus(window, cx);
        warn_of_missing_folder(window, cx);
        start(window, cx);

        Self {
            library,
            game: None,
            switching: false,
            waiting: None,
            watching: None,
            _subscriptions: subscriptions,
        }
    }

    /// The library.
    #[must_use]
    pub fn library(&self) -> &Entity<LibraryView> {
        &self.library
    }

    /// The game that is open, when there is one.
    #[must_use]
    pub fn game(&self) -> Option<&Entity<GameView>> {
        self.game.as_ref()
    }

    /// Open the game that was chosen in the library.
    fn on_open(
        &mut self,
        _: &Entity<LibraryView>,
        OpenApp(app): &OpenApp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.switching {
            self.stop_switching(window, cx);
        }

        self.ask_to_open(app.clone(), window, cx);
    }

    /// Do something with the game that is open, when there is one.
    fn with_game(
        &self,
        cx: &mut Context<Self>,
        act: impl FnOnce(&mut GameView, &mut Context<GameView>),
    ) {
        if let Some(game) = &self.game {
            game.update(cx, act);
        }
    }

    /// How many changes the open game has that Steam does not.
    fn unstored(&self, cx: &Context<Self>) -> usize {
        self.game
            .as_ref()
            .map_or(0, |game| game.read(cx).change_count())
    }

    /// Open a game, unless it is open already.
    fn ask_to_open(&mut self, app: App, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.game.as_ref().map(|game| game.read(cx).app().id);

        if open != Some(app.id) {
            self.go(Way::ToGame(app), window, cx);
        }
    }

    /// Go back to the library, when a game is open.
    fn ask_to_leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.game.is_some() {
            self.go(Way::ToLibrary, window, cx);
        }
    }

    /// Whether the window may close at once. Otherwise it is asked about, or waited for.
    fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.unstored(cx) == 0 && self.held_by(&Way::Out, cx).is_none() {
            return true;
        }

        // What is open makes room, be it the settings or another question, and nothing comes of it.
        window.close_all_dialogs(cx);
        self.go(Way::Out, window, cx);

        false
    }

    /// Close the window, once nothing would be lost with it.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.may_close(window, cx) {
            window.remove_window();
        }
    }

    /// What going some way has to wait for now, when it does.
    fn held_by(&self, way: &Way, cx: &Context<Self>) -> Option<Hold> {
        let game = self.game.as_ref();

        if game.is_some_and(|game| game.read(cx).is_changing()) {
            Some(Hold::Steam)
        } else if matches!(way, Way::Out) && Files::global(cx).read(cx).is_moving() {
            Some(Hold::Files)
        } else {
            None
        }
    }

    /// Leave the game that is open, when one is. When it has changes that were not stored, ask
    /// first.
    ///
    /// What Samrr is in the middle of is waited for. When it goes wrong, that is said in this
    /// window and nowhere else, so the window stays.
    fn go(&mut self, way: Way, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(hold) = self.held_by(&way, cx) {
            if self.waiting.replace((way, hold)).is_none() {
                let text = match hold {
                    Hold::Steam => say("wait.steam"),
                    Hold::Files => say("wait.files"),
                };

                window.push_notification(passing(NotificationType::Info, text), cx);
            }

            return;
        }

        let game = self.game.as_ref().map(|game| game.read(cx));

        match game.filter(|game| game.change_count() > 0) {
            Some(game) => game.leaving().ask(
                move |this: &mut Self, window, cx| this.gone(&way, window, cx),
                window,
                cx,
            ),
            None => self.gone(&way, window, cx),
        }
    }

    /// Go where it was to be gone after something, once that is over, unless it went wrong.
    fn go_on(&mut self, after: Hold, went_well: bool, window: &mut Window, cx: &mut Context<Self>) {
        let is_over = self
            .waiting
            .as_ref()
            .is_some_and(|(way, hold)| *hold == after && self.held_by(way, cx) != Some(after));

        if is_over
            && let Some((way, _)) = self.waiting.take()
            && went_well
        {
            self.go(way, window, cx);
        }
    }

    /// Leave the game that is open, whose agent ends with it.
    fn gone(&mut self, way: &Way, window: &mut Window, cx: &mut Context<Self>) {
        let app = match way {
            Way::Out => return window.remove_window(),
            Way::ToGame(app) => Some(app.clone()),
            Way::ToLibrary => None,
        };
        let app_id = app.as_ref().map(|app| app.id);
        let learned = self.game.as_ref().and_then(|game| {
            let game = game.read(cx);

            Some((game.app().id, game.progress()?, game.read_for()?))
        });

        if let Some((app_id, progress, (account, at))) = learned {
            self.library.update(cx, |library, cx| {
                library.learn(app_id, progress, account, at, cx);
            });
        }

        self.game = app.map(|app| cx.new(|cx| GameView::new(app, window, cx)));
        self.watching = self.game.as_ref().map(|game| {
            cx.observe_in(game, window, |this, game, window, cx| {
                let went_well = game.read(cx).went_well();

                this.go_on(Hold::Steam, went_well, window, cx);
            })
        });
        self.library
            .update(cx, |library, cx| library.set_open(app_id, window, cx));
        self.switching = false;
        cx.notify();

        if self.game.is_none() {
            self.library.read(cx).search_focus(cx).focus(window, cx);
        }
    }

    /// Go to the field that searches the library, which is behind the name of the game while
    /// one is open. When it is there already, put it away.
    fn search_library(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.switching {
            self.stop_switching(window, cx);
            return;
        }

        self.switching = self.game.is_some();
        self.library.read(cx).search_focus(cx).focus(window, cx);
        cx.notify();
    }

    /// Put the library behind the name of the game away, for it to be whole the next time.
    fn stop_switching(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.switching = false;
        self.library
            .update(cx, |library, cx| library.clear_menu(window, cx));
        cx.notify();
    }

    /// The bar the window is moved by, with the game that is open and what is done to all of it.
    ///
    /// Where there is little room, the name of the game gives way, and never the buttons.
    fn render_title_bar(&self, wide: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let (left, actions) = match &self.game {
            Some(game) => (
                self.render_switcher(game, wide, cx).into_any_element(),
                game.update(cx, |game, cx| game.render_bar(cx).into_any_element()),
            ),
            None => (
                h_flex()
                    .gap_2()
                    .when(HAS_NAME, |bar| {
                        bar.child(logo(px(20.)))
                            .child(spoken("app-name", "Samrr").text_sm().font_medium())
                    })
                    .into_any_element(),
                // That of a game that is open is among what can be done with it.
                button("history")
                    .ghost()
                    .small()
                    .icon(IconName::RotateCcwClock)
                    .tooltip(say("history.about"))
                    .accessibility_label(say("history"))
                    .on_click(|_, window, cx| open_history(None, window, cx))
                    .into_any_element(),
            ),
        };

        TitleBar::new()
            .h(BAR_HEIGHT)
            // Where the window draws its own buttons, this one closes it without asking.
            .on_close_window(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .child(
                // The bar itself is always from left to right, with room at the left only.
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .when(is_from_the_right(), |bar| bar.pr(px(12.)))
                    .justify_between()
                    .child(left)
                    .child(
                        on_the_bar().gap_1().me(px(8.), cx).child(actions).child(
                            button("settings")
                                .ghost()
                                .small()
                                .icon(IconName::Settings)
                                .tooltip_with_action(say("settings"), &OpenSettings, None)
                                .on_click(|_, window, cx| open_settings(window, cx)),
                        ),
                    ),
            )
    }

    /// The game that is open, which opens the library to choose another.
    fn render_switcher(
        &self,
        game: &Entity<GameView>,
        wide: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (app, progress, is_loading) = {
            let game = game.read(cx);
            (game.app().clone(), game.progress_text(), game.is_loading())
        };
        let library = self.library.clone();

        let trigger = button("switch-game")
            .outline()
            .accessibility_label(say_with("bar.switch.name", &[("name", &app.name)]))
            .tooltip_with_action(say("bar.switch"), &SearchLibrary, None)
            .dropdown_caret(true)
            .child(
                h_flex()
                    .gap_2()
                    .child(app_picture(&app, px(43.), cx))
                    .child(
                        div()
                            .id("game-name")
                            .test_support()
                            .max_w(px(if wide { 260. } else { 150. }))
                            .truncate()
                            .font_semibold()
                            .child(SharedString::from(app.name.clone())),
                    )
                    .children(difference_mark(&app, cx)),
            );

        h_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(
                on_the_bar()
                    .gap_2()
                    .child(
                        button("back")
                            .ghost()
                            .small()
                            .icon(if is_from_the_right() {
                                IconName::ArrowRight
                            } else {
                                IconName::ArrowLeft
                            })
                            .tooltip_with_action(say("bar.back"), &GoBack, None)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.ask_to_leave(window, cx)),
                            ),
                    )
                    .child(
                        Popover::new("library-popover")
                            .p_0()
                            .open(self.switching)
                            .track_focus(&self.library.read(cx).search_focus(cx))
                            .on_open_change(cx.listener(|this, open: &bool, window, cx| {
                                if *open {
                                    this.switching = true;
                                    cx.notify();
                                } else {
                                    this.stop_switching(window, cx);
                                }
                            }))
                            .trigger(trigger)
                            .content(move |_, _, _| {
                                div().w(px(420.)).h(px(520.)).child(library.clone())
                            }),
                    ),
            )
            .child(match progress {
                Some(progress) => spoken("unlocked-count", progress)
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .into_any_element(),
                None if is_loading => div()
                    .id("unlocked-count-loading")
                    .test_support()
                    .child(bone(px(110.), px(12.)))
                    .into_any_element(),
                None => div().into_any_element(),
            })
    }

    /// What the window shows when there is no library to show.
    fn render_failure(error: &AgentError, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let explanation = match error.kind {
            AgentErrorKind::NotRunning => say("trouble.library.text").to_owned(),
            _ => error_text(error),
        };

        notice(
            "failure",
            IconName::Unplug,
            error_title(error.kind),
            explanation,
            cx,
        )
        .test_support()
        .child(
            h_flex()
                .mt_4()
                .gap_2()
                .when(error.kind == AgentErrorKind::NotRunning, |this| {
                    this.child(
                        button("open-steam")
                            .label(say("trouble.open_steam"))
                            .on_click(|_, _, cx| cx.open_url(OPEN_STEAM)),
                    )
                })
                .child(
                    button("try-again")
                        .primary()
                        .label(say("try_again"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.library
                                .update(cx, |library, cx| library.load(window, cx));
                        })),
                ),
        )
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wide = is_wide(window);
        let library = self.library.read(cx);
        let failure = library.failure().filter(|_| !library.has_apps()).cloned();

        // A game that is open stays, with what was changed in it, whatever happens to the list. So
        // does a list that could not be read again.
        let content = match (&self.game, failure) {
            (Some(game), _) => game.clone().into_any_element(),
            (None, Some(error)) => Self::render_failure(&error, cx).into_any_element(),
            (None, None) => self.library.clone().into_any_element(),
        };

        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_start(cx)
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|this, _, window, cx| this.ask_to_leave(window, cx)),
            )
            .child(self.render_title_bar(wide, cx))
            .child(div().flex_1().min_h_0().child(content))
    }
}

/// Room for buttons on the bar at the top of the window.
///
/// Windows drags the window by whatever the pointer reaches the bar through, and a click there
/// never arrives. So the bar is covered behind them.
fn on_the_bar() -> Div {
    h_flex().flex_none().occlude()
}

/// Do what the keyboard asks for, wherever the focus is, and also when it is nowhere, as when
/// the window has just opened.
fn listen_to_keys(window: &Window, cx: &mut Context<MainView>) {
    on_key(window, cx, |this, _: &SearchLibrary, window, cx| {
        this.search_library(window, cx);
    });
    on_key(window, cx, |this, _: &GoBack, window, cx| {
        this.ask_to_leave(window, cx);
    });
    on_key(window, cx, |_, _: &OpenSettings, window, cx| {
        open_settings(window, cx);
    });
    on_any_key(window, cx, |this, _: &Quit, window, cx| {
        this.close(window, cx);
    });
    on_key(window, cx, |this, _: &StoreChanges, window, cx| {
        this.with_game(cx, |game, cx| game.store(window, cx));
    });
    on_key(window, cx, |this, _: &Reload, window, cx| {
        if this.game.is_some() {
            this.with_game(cx, |game, cx| game.ask_to_reload(window, cx));
        } else if !this.library.read(cx).is_loading() {
            this.library
                .update(cx, |library, cx| library.load(window, cx));
        }
    });
    on_key(window, cx, |this, _: &SearchAchievements, window, cx| {
        this.with_game(cx, |game, cx| game.focus_search(window, cx));
    });
}

/// Do something for an action in the window, unless a dialog waits for its answer.
fn on_key<A: Action + Clone>(
    window: &Window,
    cx: &mut Context<MainView>,
    act: impl Fn(&mut MainView, &A, &mut Window, &mut Context<MainView>) + Clone + 'static,
) {
    on_any_key(window, cx, move |this, action, window, cx| {
        if !window.has_active_dialog(cx) {
            act(this, action, window, cx);
        }
    });
}

/// Do something for an action in the window, whatever is in front of it.
fn on_any_key<A: Action + Clone>(
    window: &Window,
    cx: &mut Context<MainView>,
    act: impl Fn(&mut MainView, &A, &mut Window, &mut Context<MainView>) + Clone + 'static,
) {
    let (window, this) = (window.window_handle(), cx.weak_entity());

    // The one of the whole app, and not the one of the context, which minds the focus.
    gpui_kit::App::on_action(cx, move |action: &A, cx| {
        let (this, act, action) = (this.clone(), act.clone(), action.clone());

        // The window is still busy with the key that was pressed.
        cx.defer(move |cx| {
            // Once the window or its view is gone, there is nothing to act on.
            let _ = window.update(cx, |_, window, cx| {
                let _ = this.update(cx, |this, cx| act(this, &action, window, cx));
            });
        });
    });
}

/// Tell the player about the risk when they do not know of it yet, and look for a newer Samrr once
/// they do.
fn start(window: &Window, cx: &mut Context<MainView>) {
    if Settings::get(cx).understood {
        Updates::look(tell_of_newer, window, cx);
        return;
    }

    // The window can show something once it is there, which it is not quite.
    cx.defer_in(window, |_, window, cx| {
        let next = |window: &mut Window, cx: &mut gpui_kit::App| {
            Updates::look(tell_of_newer, window, cx);
        };

        show_disclaimer(next, window, cx);
    });
}

/// Say that there is a newer Samrr, and where.
fn tell_of_newer(version: &str, window: &mut Window, cx: &mut gpui_kit::App) {
    let notice = passing(
        NotificationType::Info,
        say_with("newer.out", &[("version", &version)]),
    )
    .action(|_, _, _| {
        button("get-newer")
            .primary()
            .label(say("newer.see"))
            .on_click(|_, _, cx| cx.open_url(DOWNLOAD))
    });
    window.push_notification(notice, cx);
}

/// Say when the folder the player chose is not there, as when its disk is not plugged in. What
/// is changed meanwhile is not in it when it is back.
fn warn_of_missing_folder(window: &Window, cx: &mut Context<MainView>) {
    let files = Files::global(cx);
    let files = files.read(cx);
    let is_missing = matches!(
        files.storage().problem(),
        Some(StorageError::Missing { .. })
    );

    let Some(text) = files.problem_text().filter(|_| is_missing) else {
        return;
    };

    // The window can show something once it is there, which it is not quite.
    cx.defer_in(window, move |_, window, cx| {
        window.push_notification(passing(NotificationType::Warning, text), cx);
    });
}
