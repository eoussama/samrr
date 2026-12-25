//! Everything in the window.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, StyledExt as _, TitleBar, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    Action, Context, Entity, MouseButton, NavigationDirection, Pixels, SharedString, Subscription,
    TestSupportExt as _, Window, div, px,
};
use samrr_agent::{AgentError, AgentErrorKind};
use samrr_library::App;
use samrr_storage::StorageError;

use super::game::{GameView, WIDE};
use super::library::{LibraryEvent, LibraryView};
use super::settings::open_settings;
use crate::actions::{
    GoBack, OpenSettings, Quit, Reload, SearchAchievements, SearchLibrary, StoreChanges,
};
use crate::helpers::{
    Clickable as _, answers, bone, difference_mark, error_title, kind_icon, logo, notice,
    picture_frame,
};
use crate::services::{Files, Pictures, apply_appearance};

/// How high the bar at the top of the window is.
pub(crate) const BAR_HEIGHT: Pixels = px(46.);

/// The address that opens Steam.
const OPEN_STEAM: &str = "steam://open/main";

/// Everything in the window: the library, and the game that is open.
pub struct MainView {
    library: Entity<LibraryView>,
    game: Option<Entity<GameView>>,

    /// Whether another game is being chosen while one is open.
    switching: bool,

    _subscriptions: Vec<Subscription>,
}

impl MainView {
    /// Show the library, with no game open.
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let library = cx.new(|cx| LibraryView::new(window, cx));

        let subscriptions = vec![
            cx.subscribe_in(&library, window, Self::on_library),
            cx.observe_window_appearance(window, |_, window, cx| apply_appearance(window, cx)),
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

        Self {
            library,
            game: None,
            switching: false,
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

    /// Do what the library asks for.
    fn on_library(
        &mut self,
        _: &Entity<LibraryView>,
        event: &LibraryEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            LibraryEvent::Open(app) => {
                self.stop_switching(window, cx);
                self.ask_to_open(app.clone(), window, cx);
            }
            LibraryEvent::ConnectionChanged => cx.notify(),
        }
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

    /// Open a game, unless it is open already. When the one that is open has changes that
    /// were not stored, ask first.
    fn ask_to_open(&mut self, app: App, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .game
            .as_ref()
            .is_some_and(|game| game.read(cx).app().id == app.id)
        {
            return;
        }

        if self.unstored(cx) == 0 {
            self.open(app, window, cx);
            return;
        }

        self.ask_to_discard(window, cx, move |this, window, cx| {
            this.open(app.clone(), window, cx);
        });
    }

    /// Open a game in place of the one that is open, whose agent ends with it.
    fn open(&mut self, app: App, window: &mut Window, cx: &mut Context<Self>) {
        let app_id = app.id;

        self.game = Some(cx.new(|cx| GameView::new(app, window, cx)));
        self.library
            .update(cx, |library, cx| library.set_open(Some(app_id), cx));
        cx.notify();
    }

    /// Go back to the library, and end the agent of the game that is open. When it has changes
    /// that were not stored, ask first.
    fn ask_to_leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.game.is_none() {
            return;
        }

        if self.unstored(cx) == 0 {
            self.leave(window, cx);
        } else {
            self.ask_to_discard(window, cx, Self::leave);
        }
    }

    /// Go back to the library.
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.game = None;
        self.library
            .update(cx, |library, cx| library.set_open(None, cx));
        self.stop_switching(window, cx);
        self.library.read(cx).search_focus(cx).focus(window, cx);
    }

    /// Whether the window may close. When there are changes that were not stored, ask first.
    fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.unstored(cx) == 0 {
            return true;
        }

        if !window.has_active_dialog(cx) {
            self.ask_to_discard(window, cx, |_, window, _| window.remove_window());
        }

        false
    }

    /// Close the window, once nothing would be lost with it.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.may_close(window, cx) {
            window.remove_window();
        }
    }

    /// Ask whether the changes that were not stored can go, and go on when they can.
    fn ask_to_discard(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        go_on: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let Some(game) = &self.game else {
            return;
        };

        let game = game.read(cx);
        let title = format!("Leave {} without storing?", game.app().name);
        let explanation = game.unstored_text();
        let this = cx.weak_entity();
        let go_on = std::rc::Rc::new(go_on);

        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, go_on) = (this.clone(), go_on.clone());

            alert
                .title(title.clone())
                .description(explanation.clone())
                .footer(answers(
                    "Keep editing",
                    "Discard changes",
                    ButtonVariant::Danger,
                ))
                .on_ok(move |_, window, cx| {
                    // Once the view is gone, so is what was to be done with it.
                    let _ = this.update(cx, |this, cx| go_on(this, window, cx));

                    true
                })
        });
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

    /// Put the library away, for it to be whole the next time.
    fn stop_switching(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.switching = false;
        self.library
            .update(cx, |library, cx| library.clear_search(window, cx));
        cx.notify();
    }

    /// The bar the window is moved by, with the game that is open and what is done to all of it.
    ///
    /// Where there is little room, the name of the game gives way, and never the buttons.
    fn render_title_bar(&self, wide: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let (left, actions) = match &self.game {
            Some(game) => (
                self.render_switcher(game, wide, cx).into_any_element(),
                Some(game.update(cx, |game, cx| game.render_bar(cx).into_any_element())),
            ),
            None => (
                h_flex()
                    .gap_2()
                    .child(logo(px(20.)))
                    .child(div().text_sm().font_medium().child("Samrr"))
                    .into_any_element(),
                None,
            ),
        };

        TitleBar::new()
            .h(BAR_HEIGHT)
            // Where the window draws its own buttons, this one closes it without asking.
            .on_close_window(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .child(left)
            .child(
                h_flex().flex_none().gap_1().pr_2().children(actions).child(
                    Button::new("settings")
                        .ghost()
                        .small()
                        .icon(IconName::Settings)
                        .tooltip_with_action("Settings", &OpenSettings, None)
                        .accessibility_label("Settings")
                        .cursor_pointer()
                        // Windows drags the window by whatever the pointer reaches the bar
                        // through, and a click there never arrives.
                        .occlude()
                        .on_click(|_, window, cx| open_settings(window, cx)),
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
        let artwork = Pictures::global(cx).update(cx, |it, _| it.artwork(&app.artwork));
        let library = self.library.clone();

        let trigger = Button::new("switch-game")
            .outline()
            .accessibility_label(format!("{}, choose another game", app.name))
            .tooltip_with_action("Choose another game", &SearchLibrary, None)
            .dropdown_caret(true)
            .cursor_pointer()
            .child(
                h_flex()
                    .gap_2()
                    .child(picture_frame(
                        artwork,
                        px(43.),
                        px(20.),
                        kind_icon(app.kind),
                        cx,
                    ))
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
                Button::new("back")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowLeft)
                    .tooltip_with_action("Back to the library", &GoBack, None)
                    .accessibility_label("Back to the library")
                    .cursor_pointer()
                    .occlude()
                    .on_click(cx.listener(|this, _, window, cx| this.ask_to_leave(window, cx))),
            )
            .child(
                // The popover listens behind the button, so it is both of them that cover the
                // bar, which Windows would drag the window by.
                div().id("switcher").flex_none().occlude().child(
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
                Some(progress) => div()
                    .id("unlocked-count")
                    .test_support()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(progress)
                    .into_any_element(),
                None if is_loading => bone(px(110.), px(12.)).into_any_element(),
                None => div().into_any_element(),
            })
    }

    /// What the window shows when there is no library to show.
    fn render_failure(&self, error: &AgentError, cx: &mut Context<Self>) -> impl IntoElement {
        let explanation = match error.kind {
            AgentErrorKind::NotRunning => {
                "Samrr talks to Steam through the Steam client. Start it, sign in, and try again."
                    .to_owned()
            }
            _ => error.message.clone(),
        };

        notice(IconName::Unplug, error_title(error.kind), explanation, cx)
            .id("failure")
            .child(
                h_flex()
                    .mt_4()
                    .gap_2()
                    .when(error.kind == AgentErrorKind::NotRunning, |this| {
                        this.child(
                            Button::new("open-steam")
                                .label("Open Steam")
                                .cursor_pointer()
                                .on_click(|_, _, cx| cx.open_url(OPEN_STEAM)),
                        )
                    })
                    .child(
                        Button::new("try-again")
                            .primary()
                            .label("Try again")
                            .loading(self.library.read(cx).is_loading())
                            .clickable(!self.library.read(cx).is_loading())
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
        let wide = window.viewport_size().width >= WIDE;
        let failure = self.library.read(cx).failure().cloned();

        // A game that is open stays, with what was changed in it, whatever happens to the list.
        let content = match (&self.game, failure) {
            (Some(game), _) => game.clone().into_any_element(),
            (None, Some(error)) => self.render_failure(&error, cx).into_any_element(),
            (None, None) => self.library.clone().into_any_element(),
        };

        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|this, _, window, cx| this.ask_to_leave(window, cx)),
            )
            .child(self.render_title_bar(wide, cx))
            .child(div().flex_1().min_h_0().child(content))
    }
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
    on_key(window, cx, |this, _: &Quit, window, cx| {
        this.close(window, cx);
    });
    on_key(window, cx, |this, _: &StoreChanges, window, cx| {
        this.with_game(cx, |game, cx| game.store(window, cx));
    });
    on_key(window, cx, |this, _: &Reload, window, cx| {
        if this.game.is_some() {
            this.with_game(cx, |game, cx| game.ask_to_reload(window, cx));
        } else {
            this.library
                .update(cx, |library, cx| library.load(window, cx));
        }
    });
    on_key(window, cx, |this, _: &SearchAchievements, window, cx| {
        this.with_game(cx, |game, cx| game.focus_search(window, cx));
    });
}

/// Do something for an action in the window, unless a dialog waits for its answer.
fn on_key<A: Action>(
    window: &Window,
    cx: &mut Context<MainView>,
    act: impl Fn(&mut MainView, &A, &mut Window, &mut Context<MainView>) + Clone + 'static,
) {
    let (window, this) = (window.window_handle(), cx.weak_entity());

    // The one of the whole app, and not the one of the context, which minds the focus.
    gpui_kit::App::on_action(cx, move |action: &A, cx| {
        let (this, act, action) = (this.clone(), act.clone(), action.boxed_clone());

        // The window is still busy with the key that was pressed.
        cx.defer(move |cx| {
            // Once the window or its view is gone, there is nothing to act on.
            let _ = window.update(cx, |_, window, cx| {
                if window.has_active_dialog(cx) {
                    return;
                }

                let _ = this.update(cx, |this, cx| {
                    if let Some(action) = action.as_any().downcast_ref::<A>() {
                        act(this, action, window, cx);
                    }
                });
            });
        });
    });
}

/// Say when the folder the player chose is not there, as when its disk is not plugged in. What
/// is changed meanwhile is not in it when it is back.
fn warn_of_missing_folder(window: &Window, cx: &mut Context<MainView>) {
    let files = Files::global(cx);
    let problem = files.read(cx).storage().problem();

    let Some(StorageError::Missing { folder }) = problem else {
        return;
    };

    let text = format!(
        "{} is not there. Your user profile is used for now.",
        folder.display()
    );

    // The window can show something once it is there, which it is not quite.
    cx.defer_in(window, move |_, window, cx| {
        window.push_notification(Notification::warning(text), cx);
    });
}
