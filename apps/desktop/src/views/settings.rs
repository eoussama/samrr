//! What the player can decide about Samrr itself.

use std::path::{Path, PathBuf};

use gpui_kit::accesskit::{Role, Toggled};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::{Cancel, DialogClose};
use gpui_kit::component::link::Link;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _, ThemeConfig, WindowExt as _, h_flex,
    try_parse_color, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Div, Entity, Hsla, PathPromptOptions, Pixels, SharedString, Stateful,
    Subscription, TestSupportExt as _, Window, div, px, rgb,
};
use samrr_storage::Place;

use super::disclaimer::DISCLAIMER;
use super::main_view::DOWNLOAD;
use crate::helpers::{Clickable as _, DIALOG, button, logo, spoken};
use crate::services::{Appearance, Files, Settings, Updates, VERSION, apply_appearance};

/// The ways the window can look, in the order they are offered.
const APPEARANCES: [(Appearance, &str, &str); 3] = [
    (Appearance::System, "appearance-system", "System"),
    (Appearance::Light, "appearance-light", "Light"),
    (Appearance::Dark, "appearance-dark", "Dark"),
];

/// How wide the settings are.
const WIDTH: Pixels = px(600.);

/// How much room there is around what is on a card.
const CARD_PADDING: Pixels = px(8.);

/// How large the window is that is drawn on a card. Three of them fill the settings.
const PREVIEW: (Pixels, Pixels) = (px(160.), px(68.));

/// The color of the logo.
const BRAND: u32 = 0x00e4_3716;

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
            .child(div().text_lg().child("Settings"))
            .child(div().child(DialogClose::new().trigger(|button| {
                button
                    .ghost()
                    .small()
                    .icon(IconName::X)
                    .tooltip_with_action("Close", &Cancel, Some(DIALOG))
                    .cursor_pointer()
            })));

        dialog
            .title(title)
            .close_button(false)
            .w(WIDTH)
            .p(px(20.))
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
            let chosen = chosen.await.unwrap_or(Ok(None));

            // Once the settings are closed, there is nobody to choose anything for.
            let _ = this.update(cx, |this, cx| this.on_chosen(chosen, cx));
        })
        .detach();
    }

    /// Keep everything in the folder that was chosen, or say why none can be.
    fn on_chosen(
        &mut self,
        chosen: gpui_kit::Result<Option<Vec<PathBuf>>>,
        cx: &mut Context<Self>,
    ) {
        match chosen {
            Ok(folders) => {
                if let Some(folder) = folders.and_then(|folders| folders.into_iter().next()) {
                    self.move_to(Place::Folder(folder), cx);
                }
            }
            Err(error) => {
                self.no_picker = Some(format!("No folder can be chosen: {error}").into());
                cx.notify();
            }
        }
    }

    /// Whether the window is light or dark: a card for each, with the window drawn on it.
    fn render_appearance(cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = Settings::get(cx).appearance;
        let theme = cx.theme();
        let (light, dark) = (Look::of(&theme.light_theme), Look::of(&theme.dark_theme));

        let cards = APPEARANCES.map(|(it, id, name)| {
            let chosen = it == appearance;
            let window = div()
                .w(PREVIEW.0)
                .h(PREVIEW.1)
                .rounded(px(5.))
                .overflow_hidden()
                .border_1()
                .border_color(cx.theme().border);

            choice(id, name, chosen, true, cx)
                .flex_1()
                .min_w_0()
                .p(CARD_PADDING)
                .rounded(px(8.))
                .border_1()
                .border_color(if chosen {
                    cx.theme().primary
                } else {
                    cx.theme().border
                })
                .when(chosen, |card| card.bg(cx.theme().list_active))
                .child(match it {
                    Appearance::Light => window.child(light.draw()),
                    Appearance::Dark => window.child(dark.draw()),
                    // Half of each, as it can be either.
                    Appearance::System => window.relative().child(light.draw()).child(
                        div()
                            .id("dark-half")
                            .test_support()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right_0()
                            .w(PREVIEW.0 / 2.)
                            .overflow_hidden()
                            .child(
                                div()
                                    .id("dark-whole")
                                    .test_support()
                                    .w(PREVIEW.0)
                                    .ml(-PREVIEW.0 / 2.)
                                    .child(dark.draw()),
                            ),
                    ),
                })
                .child(
                    h_flex()
                        .pt_2()
                        .gap_2()
                        .text_sm()
                        .child(dot(chosen, cx))
                        .child(name),
                )
                .on_click(cx.listener(move |_, _, window, cx| {
                    Settings::update(cx, |settings| settings.appearance = it);
                    apply_appearance(window, cx);
                    cx.notify();
                }))
                .test_support()
        });

        section("Appearance", None, cx).child(h_flex().gap_3().children(cards))
    }

    /// Where everything is kept, and where else it can be.
    fn render_places(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let files = self.files.read(cx);
        let place = files.storage().place().clone();
        let can = !files.is_moving();
        let in_folder = matches!(place, Place::Folder(_));

        section(
            "Files",
            Some("Where Samrr keeps its settings and the pictures it downloads."),
            cx,
        )
        .child(
            group(cx)
                .child(
                    Self::render_place(
                        "place-program",
                        "Beside Samrr",
                        "Take its folder along, and everything comes with it.",
                        place == Place::Program,
                        can,
                        |this, _, cx| this.move_to(Place::Program, cx),
                        cx,
                    )
                    .test_support(),
                )
                .child(
                    Self::render_place(
                        "place-profile",
                        "In your user profile",
                        "Where the system expects programs to keep their files.",
                        place == Place::Profile,
                        can,
                        |this, _, cx| this.move_to(Place::Profile, cx),
                        cx,
                    )
                    .test_support(),
                )
                .child(
                    Self::render_place(
                        "place-folder",
                        "In a folder you choose",
                        "Samrr makes a folder of its own in it.",
                        in_folder,
                        can,
                        Self::choose_folder,
                        cx,
                    )
                    .when(in_folder, |row| {
                        row.child(
                            button("change-folder")
                                .small()
                                .outline()
                                .flex_none()
                                .label("Change…")
                                .clickable(can)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    // The row is not to take this for a click on itself.
                                    cx.stop_propagation();
                                    this.choose_folder(window, cx);
                                })),
                        )
                    })
                    .test_support(),
                )
                .child(self.render_state(cx)),
        )
    }

    /// One of the places, which is moved to when it is clicked.
    fn render_place(
        id: &'static str,
        name: &'static str,
        explanation: &'static str,
        chosen: bool,
        can: bool,
        choose: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let over = theme.list_hover;

        choice(id, name, chosen, can, cx)
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .px_4()
            .py_1p5()
            .border_b_1()
            .border_color(theme.border)
            .when(chosen, |row| row.bg(theme.list_active))
            .when(can && !chosen, |row| row.hover(|row| row.bg(over)))
            .child(dot(chosen, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_sm().font_medium().child(name))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(explanation),
                    ),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                if can && !chosen {
                    choose(this, window, cx);
                }
            }))
    }

    /// Where everything is now, and what stands in the way of where it should be.
    fn render_state(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let files = self.files.read(cx);
        let storage = files.storage();
        let is_moving = files.is_moving();
        let state = if is_moving {
            "Moving everything…".into()
        } else {
            path_text(storage.folder())
        };

        let wrong: Option<SharedString> = self
            .no_picker
            .clone()
            .or_else(|| files.error_text().map(Into::into))
            .or_else(|| {
                let problem = storage.problem()?;

                Some(format!("Your user profile is used for now, because {problem}.").into())
            })
            .filter(|_| !is_moving);

        v_flex()
            .gap_1()
            .px_4()
            .py_1p5()
            .text_xs()
            .children(wrong.map(|wrong| {
                spoken("files-problem", wrong)
                    .test_support()
                    .text_color(theme.danger)
            }))
            .child(
                h_flex()
                    .gap_2()
                    .text_color(theme.muted_foreground)
                    .child(if is_moving {
                        Spinner::new().xsmall().into_any_element()
                    } else {
                        Icon::new(IconName::Folder).xsmall().into_any_element()
                    })
                    .child(
                        spoken("files-state", state)
                            .test_support()
                            .flex_1()
                            .min_w_0(),
                    ),
            )
    }
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("settings-view")
            .pt_2()
            .gap_6()
            .child(Self::render_appearance(cx))
            .child(self.render_places(cx))
            .child(render_about(cx))
    }
}

/// The colors a window is drawn with on a card.
struct Look {
    bar: Hsla,
    page: Hsla,
    line: Hsla,
    text: Hsla,
    button: Hsla,
}

impl Look {
    /// The colors of a theme. One that it leaves to the components is seen through.
    fn of(theme: &ThemeConfig) -> Self {
        let colors = &theme.colors;
        let color = |name: &Option<SharedString>| {
            name.as_ref()
                .and_then(|name| try_parse_color(name).ok())
                .unwrap_or_default()
        };

        Self {
            bar: color(&colors.title_bar),
            page: color(&colors.background),
            line: color(&colors.border),
            text: color(&colors.muted_foreground).opacity(0.55),
            button: color(&colors.primary),
        }
    }

    /// The window as it is with a game open: a bar, a table, and what is to change beside it.
    fn draw(&self) -> Div {
        let bar = |width: f32, height: f32| div().w(px(width)).h(px(height)).rounded(px(1.5));

        v_flex()
            .w(PREVIEW.0)
            .h(PREVIEW.1)
            .bg(self.page)
            .child(
                h_flex()
                    .flex_none()
                    .h(px(14.))
                    .px(px(6.))
                    .gap(px(4.))
                    .bg(self.bar)
                    .border_b_1()
                    .border_color(self.line)
                    .child(div().size(px(6.)).rounded_full().bg(rgb(BRAND)))
                    .child(bar(34., 3.).bg(self.text)),
            )
            .child(
                h_flex()
                    .flex_1()
                    .items_start()
                    .child(
                        v_flex()
                            .flex_1()
                            .p(px(6.))
                            .gap(px(6.))
                            .children([56., 42., 62.].map(|width| {
                                h_flex()
                                    .gap(px(5.))
                                    .child(bar(7., 7.).bg(self.line))
                                    .child(bar(width, 3.).bg(self.text))
                            })),
                    )
                    .child(
                        v_flex()
                            .flex_none()
                            .w(px(44.))
                            .h_full()
                            .p(px(6.))
                            .justify_between()
                            .bg(self.bar)
                            .border_l_1()
                            .border_color(self.line)
                            .child(bar(24., 3.).bg(self.text))
                            .child(bar(31., 8.).bg(self.button)),
                    ),
            )
    }
}

/// Which Samrr this is, who made it, and how to thank them.
fn render_about(cx: &App) -> impl IntoElement {
    let link_button = |id, name, icon, address: &'static str| {
        button(id)
            .small()
            .outline()
            .icon(icon)
            .label(name)
            .on_click(move |_, _, cx| cx.open_url(address))
    };

    // The first time it was told in a corner, and this is where it can be found again.
    let newer = Updates::newer(cx).map(|version| {
        button("newer")
            .small()
            .primary()
            .label(format!("Get Samrr {version}"))
            .on_click(|_, _, cx| cx.open_url(DOWNLOAD))
    });

    section("About", None, cx).child(
        group(cx)
            .child(
                h_flex()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .child(logo(px(34.)))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .id("version")
                                    .test_support()
                                    .text_sm()
                                    .font_medium()
                                    .child(format!("Samrr {VERSION}")),
                            )
                            .child(
                                h_flex()
                                    .gap_1()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Made by")
                                    .child(
                                        div().id("author").test_support().child(
                                            Link::new("author-link")
                                                .href("https://ouss.es")
                                                .child("Oussama Essamadi"),
                                        ),
                                    ),
                            )
                            .child(
                                div().id("disclaimer").test_support().text_xs().child(
                                    Link::new("disclaimer-link")
                                        .href(DISCLAIMER)
                                        .child("Use it at your own risk"),
                                ),
                            ),
                    )
                    .child(
                        v_flex()
                            .flex_none()
                            .items_end()
                            .gap_2()
                            .child(link_button(
                                "tip",
                                "Leave a tip",
                                IconName::Coffee,
                                "https://to.ouss.es/tip",
                            ))
                            .child(link_button(
                                "sponsor",
                                "Sponsor on GitHub",
                                IconName::Heart,
                                "https://to.ouss.es/sponsor",
                            )),
                    ),
            )
            .child(line(cx).child(render_updates(cx)).children(newer)),
    )
}

/// Whether Samrr looks for a newer one, as a box to tick.
fn render_updates(cx: &App) -> Checkbox {
    Checkbox::new("updates")
        .small()
        .label("Tell me when there is a newer Samrr")
        .tooltip("Asks GitHub once a day, when Samrr opens")
        .cursor_pointer()
        .checked(Settings::get(cx).updates)
        .on_click(|wanted, window, cx| {
            Settings::update(cx, |settings| settings.updates = *wanted);
            window.refresh();
        })
}

/// A line under what a part of the settings starts with.
fn line(cx: &App) -> Div {
    h_flex()
        .justify_between()
        .min_h(px(42.))
        .px_4()
        .py_2()
        .border_t_1()
        .border_color(cx.theme().border)
        .text_sm()
}

/// Something that is chosen among others by clicking anywhere on it, or from the keyboard.
fn choice(
    id: &'static str,
    name: &'static str,
    chosen: bool,
    can: bool,
    cx: &App,
) -> Stateful<Div> {
    let ring = cx.theme().ring;

    div()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(name)
        .aria_toggled(if chosen {
            Toggled::True
        } else {
            Toggled::False
        })
        .focusable()
        .tab_stop(true)
        .focus_visible(|it| it.border_color(ring))
        .when(can, Styled::cursor_pointer)
        .when(!can, |it| it.opacity(0.6))
}

/// The dot that says which of them is chosen.
fn dot(chosen: bool, cx: &App) -> Div {
    let theme = cx.theme();

    h_flex()
        .flex_none()
        .size(px(16.))
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(if chosen { theme.primary } else { theme.input })
        .when(chosen, |dot| {
            dot.bg(theme.primary).child(
                div()
                    .size(px(6.))
                    .rounded_full()
                    .bg(theme.primary_foreground),
            )
        })
}

/// Rows that belong together, in a frame.
fn group(cx: &App) -> Div {
    v_flex()
        .rounded(px(8.))
        .border_1()
        .border_color(cx.theme().border)
        .overflow_hidden()
}

/// A part of the settings, under its name.
fn section(name: &'static str, explanation: Option<&'static str>, cx: &App) -> Div {
    v_flex()
        .gap_3()
        .child(
            v_flex()
                .child(div().font_semibold().child(name))
                .children(explanation.map(|explanation| {
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(explanation)
                })),
        )
}

/// A path as a text.
fn path_text(path: &Path) -> SharedString {
    path.display().to_string().into()
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;
    use samrr_storage::Homes;

    use super::*;

    #[gpui_kit::test]
    fn says_when_the_system_has_no_way_to_choose_a_folder(cx: &mut TestAppContext) {
        let folder = tempfile::tempdir().unwrap();
        let homes = Homes {
            program: Some(folder.path().to_owned()),
            ..Homes::default()
        };

        cx.update(|cx| Files::init(homes, false, cx));
        let settings = cx.update(|cx| cx.new(SettingsView::new));

        settings.update(cx, |settings, cx| {
            let error = std::io::Error::other("there is no portal");
            settings.on_chosen(Err(error.into()), cx);
            assert_eq!(
                settings.no_picker.as_deref(),
                Some("No folder can be chosen: there is no portal"),
            );

            // Never mind is no error, and moves nothing.
            settings.on_chosen(Ok(None), cx);
            assert!(!settings.files.read(cx).is_moving());
        });
    }
}
