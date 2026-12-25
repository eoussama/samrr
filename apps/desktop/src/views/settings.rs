//! What the player can decide about Samrr itself.

use std::path::Path;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogClose;
use gpui_kit::component::link::Link;
use gpui_kit::component::radio::Radio;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, PathPromptOptions, SharedString, Subscription,
    TestSupportExt as _, Window, div, px,
};
use samrr_storage::Place;

use crate::helpers::Clickable as _;
use crate::services::{Appearance, Files, Settings, apply_appearance};

/// The ways the window can look, in the order they are offered.
const APPEARANCES: [(Appearance, &str); 3] = [
    (Appearance::System, "Same as the system"),
    (Appearance::Light, "Light"),
    (Appearance::Dark, "Dark"),
];

/// What the player can decide about Samrr itself.
pub(crate) struct SettingsView {
    files: Entity<Files>,

    /// Why no folder could be chosen, when none could.
    no_picker: Option<SharedString>,

    _subscription: Subscription,
}

/// Show the settings over the window.
pub(crate) fn open_settings(window: &mut Window, cx: &mut App) {
    let view = cx.new(SettingsView::new);

    window.open_dialog(cx, move |dialog, _, _| {
        let title = h_flex()
            .justify_between()
            .child("Settings")
            .child(div().child(DialogClose::new().trigger(|button| {
                button
                    .ghost()
                    .small()
                    .icon(IconName::X)
                    .accessibility_label("Close")
                    .cursor_pointer()
            })));

        dialog
            .title(title)
            .close_button(false)
            .w(px(540.))
            .child(view.clone())
    });
}

impl SettingsView {
    /// The settings as they are.
    fn new(cx: &mut Context<Self>) -> Self {
        let files = Files::global(cx);
        let subscription = cx.observe(&files, |_, _, cx| cx.notify());

        Self {
            files,
            no_picker: None,
            _subscription: subscription,
        }
    }

    /// Keep everything in another place.
    fn move_to(&mut self, place: Place, cx: &mut Context<Self>) {
        self.no_picker = None;
        self.files.update(cx, |files, cx| files.move_to(place, cx));
    }

    /// Ask for a folder, and keep everything in it.
    fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.no_picker = None;

        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Keep files here".into()),
        });

        cx.spawn_in(window, async move |this, cx| {
            // A window that is closed answers nothing, as does one that is told never mind.
            let Ok(chosen) = chosen.await else {
                return;
            };

            // Once the settings are closed, there is nobody to choose anything for.
            let _ = this.update(cx, |this, cx| match chosen {
                Ok(folders) => {
                    if let Some(folder) = folders.and_then(|folders| folders.into_iter().next()) {
                        this.move_to(Place::Folder(folder), cx);
                    }
                }
                Err(error) => {
                    this.no_picker = Some(format!("No folder can be chosen: {error}").into());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Whether the window is light or dark.
    fn render_appearance(cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = Settings::get(cx).appearance;

        section("Appearance", "", cx).child(
            h_flex().child(
                TabBar::new("appearance")
                    .segmented()
                    .small()
                    .selected_index(
                        APPEARANCES
                            .iter()
                            .position(|(it, _)| *it == appearance)
                            .unwrap_or_default(),
                    )
                    .children(APPEARANCES.map(|(_, name)| Tab::new().cursor_pointer().label(name)))
                    .on_click(cx.listener(|_, index: &usize, window, cx| {
                        Settings::update(cx, |it| it.appearance = APPEARANCES[*index].0);
                        apply_appearance(window, cx);
                        cx.notify();
                    })),
            ),
        )
    }

    /// Where everything is kept, and where else it can be.
    fn render_places(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let files = self.files.read(cx);
        let place = files.storage().place().clone();
        let moving = files.is_moving();

        section(
            "Files",
            "Where Samrr keeps its settings and the pictures it downloads.",
            cx,
        )
        .child(Self::render_place(
            "place-program",
            "Beside Samrr",
            "Take its folder along, and everything comes with it.".into(),
            place == Place::Program,
            moving,
            |this, _, cx| this.move_to(Place::Program, cx),
            cx,
        ))
        .child(Self::render_place(
            "place-profile",
            "In your user profile",
            "Where the system expects programs to keep their files.".into(),
            place == Place::Profile,
            moving,
            |this, _, cx| this.move_to(Place::Profile, cx),
            cx,
        ))
        .child(
            h_flex()
                .items_start()
                .gap_3()
                .child(Self::render_place(
                    "place-folder",
                    "In a folder you choose",
                    match &place {
                        Place::Folder(folder) => path_text(folder),
                        _ => "Samrr makes a folder of its own in it.".into(),
                    },
                    matches!(place, Place::Folder(_)),
                    moving,
                    Self::choose_folder,
                    cx,
                ))
                .when(matches!(place, Place::Folder(_)), |row| {
                    row.child(
                        Button::new("change-folder")
                            .small()
                            .flex_none()
                            .label("Change…")
                            .clickable(!moving)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.choose_folder(window, cx);
                            })),
                    )
                }),
        )
        .child(self.render_state(cx))
    }

    /// One of the places, which is moved to when it is clicked.
    fn render_place(
        id: &'static str,
        name: &'static str,
        explanation: SharedString,
        chosen: bool,
        moving: bool,
        choose: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        v_flex()
            .flex_1()
            .min_w_0()
            .child(
                Radio::new(id)
                    .label(name)
                    .checked(chosen)
                    .disabled(moving)
                    .when(!moving, Styled::cursor_pointer)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if !chosen {
                            choose(this, window, cx);
                        }
                    })),
            )
            .child(
                div()
                    .pl(px(24.))
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(explanation),
            )
    }

    /// Where everything is now, or what stands in the way of where it should be.
    fn render_state(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let files = self.files.read(cx);

        if files.is_moving() {
            return h_flex()
                .gap_2()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(Spinner::new().small())
                .child("Moving everything…")
                .into_any_element();
        }

        let storage = files.storage();
        let wrong: Option<SharedString> = self
            .no_picker
            .clone()
            .or_else(|| Some(format!("Nothing was moved: {}.", files.error()?).into()))
            .or_else(|| {
                let problem = storage.problem()?;

                Some(format!("Your user profile is used for now, because {problem}.").into())
            });

        v_flex()
            .gap_1()
            .text_sm()
            .children(wrong.map(|wrong| {
                div()
                    .id("files-problem")
                    .test_support()
                    .text_color(theme.danger)
                    .child(wrong)
            }))
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child(format!("Now in {}", storage.folder().display())),
            )
            .into_any_element()
    }
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("settings-view")
            .gap_6()
            .pb_2()
            .child(Self::render_appearance(cx))
            .child(self.render_places(cx))
            .child(render_about(cx))
    }
}

/// Which Samrr this is, who made it, and how to thank them.
fn render_about(cx: &App) -> impl IntoElement {
    section("About", "", cx).child(
        v_flex()
            .gap_2()
            .text_sm()
            .child(
                h_flex()
                    .gap_1()
                    .child(div().id("version").test_support().child(concat!(
                        "Samrr ",
                        env!("CARGO_PKG_VERSION"),
                        ", made by"
                    )))
                    .child(link("author", "Oussama Essamadi", "https://ouss.es")),
            )
            .child(
                h_flex()
                    .gap_4()
                    .child(link("tip", "Leave a tip", "https://to.ouss.es/tip"))
                    .child(link(
                        "sponsor",
                        "Sponsor on GitHub",
                        "https://github.com/sponsors/eoussama",
                    )),
            ),
    )
}

/// A text that opens an address in the browser.
fn link(id: &'static str, text: &'static str, address: &'static str) -> impl IntoElement {
    div()
        .id(id)
        .test_support()
        .child(Link::new(text).href(address).child(text))
}

/// A part of the settings, under its name.
fn section(name: &'static str, explanation: &'static str, cx: &App) -> Div {
    v_flex()
        .gap_3()
        .child(v_flex().child(div().font_semibold().child(name)).when(
            !explanation.is_empty(),
            |it| {
                it.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(explanation),
                )
            },
        ))
}

/// A path as a text.
fn path_text(path: &Path) -> SharedString {
    path.display().to_string().into()
}
