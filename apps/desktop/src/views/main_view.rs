//! Everything in the window.

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, StyledExt as _, TitleBar, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{Action, Context, Entity, Image, ImageFormat, Subscription, Window, div, img, px};
use samrr_agent::{AgentError, AgentErrorKind};
use samrr_library::App;

use super::game::GameView;
use super::library::{LibraryEvent, LibraryView};
use crate::actions::{Quit, ReloadGame, SearchAchievements, SearchLibrary, StoreChanges};
use crate::helpers::{count, error_title, notice};
use crate::services::{Appearance, DecodedPictures, Settings, apply_appearance};

/// How many pictures are kept ready to be drawn: several screens of them.
const DECODED_PICTURES: usize = 256;

/// The address that opens Steam.
const OPEN_STEAM: &str = "steam://open/main";

/// Everything in the window: the library, and the game that is open.
pub struct MainView {
    library: Entity<LibraryView>,
    game: Option<Entity<GameView>>,
    logo: Arc<Image>,
    pictures: Entity<DecodedPictures>,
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

        Self {
            library,
            game: None,
            logo: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!("../../../../assets/icons/128x128.png").to_vec(),
            )),
            pictures: cx.new(|cx| DecodedPictures::new(DECODED_PICTURES, cx)),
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
            LibraryEvent::Open(app) => self.ask_to_open(app.clone(), window, cx),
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

        let title = format!("Leave {} without storing?", game.read(cx).app().name);
        let explanation = format!(
            "{} not stored in Steam yet.",
            match self.unstored(cx) {
                1 => "1 change is".to_owned(),
                many => format!("{} are", count(many, "change", "changes")),
            },
        );
        let this = cx.weak_entity();
        let go_on = std::rc::Rc::new(go_on);

        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, go_on) = (this.clone(), go_on.clone());

            alert
                .title(title.clone())
                .description(explanation.clone())
                .confirm()
                .ok_text("Discard changes")
                .ok_variant(ButtonVariant::Danger)
                .cancel_text("Keep editing")
                .on_ok(move |_, window, cx| {
                    // Once the view is gone, so is what was to be done with it.
                    let _ = this.update(cx, |this, cx| go_on(this, window, cx));

                    true
                })
        });
    }

    /// The bar the window is moved by.
    fn render_title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = Settings::get(cx).appearance;
        let icon = match appearance {
            Appearance::System => IconName::Monitor,
            Appearance::Light => IconName::Sun,
            Appearance::Dark => IconName::Moon,
        };

        TitleBar::new()
            // Where the window draws its own buttons, this one closes it without asking.
            .on_close_window(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .child(
                h_flex()
                    .gap_2()
                    .child(img(self.logo.clone()).size(px(16.)))
                    .child(div().text_sm().font_medium().child("Samrr")),
            )
            .child(
                h_flex().pr_2().child(
                    Button::new("appearance")
                        .ghost()
                        .small()
                        .icon(icon)
                        .tooltip("Light or dark")
                        .accessibility_label("Light or dark")
                        .dropdown_menu(move |menu, _, _| {
                            [
                                (Appearance::System, "Same as the system"),
                                (Appearance::Light, "Light"),
                                (Appearance::Dark, "Dark"),
                            ]
                            .into_iter()
                            .fold(menu, |menu, (choice, name)| {
                                menu.item(
                                    PopupMenuItem::new(name)
                                        .checked(choice == appearance)
                                        .on_click(move |_, window, cx| {
                                            Settings::update(cx, |it| it.appearance = choice);
                                            apply_appearance(window, cx);
                                        }),
                                )
                            })
                        }),
                ),
            )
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
                                .on_click(|_, _, cx| cx.open_url(OPEN_STEAM)),
                        )
                    })
                    .child(
                        Button::new("try-again")
                            .primary()
                            .label("Try again")
                            .loading(self.library.read(cx).is_loading())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.library
                                    .update(cx, |library, cx| library.load(window, cx));
                            })),
                    ),
            )
    }

    /// The library, and the game that is open beside it.
    fn render_library(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let game = match &self.game {
            Some(game) => game.clone().into_any_element(),
            None => notice(
                IconName::Trophy,
                "Choose a game",
                "While a game is open here, Steam shows the account as playing it.",
                cx,
            )
            .into_any_element(),
        };

        h_flex()
            .size_full()
            .items_start()
            .child(
                div()
                    .flex_none()
                    .w(px(300.))
                    .h_full()
                    .border_r_1()
                    .border_color(cx.theme().sidebar_border)
                    .child(self.library.clone()),
            )
            .child(div().flex_1().min_w_0().h_full().child(game))
    }
}

impl Render for MainView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let failure = self.library.read(cx).failure().cloned();

        // A game that is open stays, with what was changed in it, whatever happens to the list.
        let content = match failure.filter(|_| self.game.is_none()) {
            Some(error) => self.render_failure(&error, cx).into_any_element(),
            None => self.render_library(cx).into_any_element(),
        };

        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .image_cache(self.pictures.clone())
            .child(self.render_title_bar(cx))
            .child(div().flex_1().min_h_0().child(content))
    }
}

/// Do what the keyboard asks for, wherever the focus is, and also when it is nowhere, as when
/// the window has just opened.
fn listen_to_keys(window: &Window, cx: &mut Context<MainView>) {
    on_key(window, cx, |this, _: &SearchLibrary, window, cx| {
        this.library
            .update(cx, |library, cx| library.focus_search(window, cx));
    });
    on_key(window, cx, |this, _: &Quit, window, cx| {
        this.close(window, cx);
    });
    on_key(window, cx, |this, _: &StoreChanges, window, cx| {
        this.with_game(cx, |game, cx| game.store(window, cx));
    });
    on_key(window, cx, |this, _: &ReloadGame, window, cx| {
        this.with_game(cx, |game, cx| game.ask_to_reload(window, cx));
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
