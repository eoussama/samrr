//! What the player can decide about Samrr itself.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use gpui_kit::accesskit::{Role, Toggled};
use gpui_kit::assets::IconName;
use gpui_kit::base::LogicalStyledExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::link::Link;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _, ThemeConfig, try_parse_color, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Div, Entity, Hsla, PathPromptOptions, Pixels, SharedString, Stateful,
    Subscription, TestSupportExt as _, Window, div, px, rgb,
};
use samrr_storage::Place;

use super::disclaimer::DISCLAIMER;
use super::main_view::DOWNLOAD;
use crate::helpers::{
    Clickable as _, button, chosen_path, logo, long, named_choice_button, open_over, spoken,
};
use crate::language::{Language, h_flex, say, say_with, spoken_language};
use crate::services::{
    Appearance, Files, Settings, Updates, VERSION, apply_appearance, apply_language,
};

/// The ways the window can look, in the order they are offered.
const APPEARANCES: [(Appearance, &str, &str); 3] = [
    (Appearance::System, "appearance-system", "settings.system"),
    (Appearance::Light, "appearance-light", "settings.light"),
    (Appearance::Dark, "appearance-dark", "settings.dark"),
];

/// The languages the window can speak, each by the name it has in itself.
static LANGUAGES: LazyLock<Vec<(Option<Language>, &str)>> = LazyLock::new(|| {
    let languages = Language::ALL.map(|language| (Some(language), language.name()));

    [(None, "settings.system")]
        .into_iter()
        .chain(languages)
        .collect()
});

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

    open_over(|| say("settings").into(), WIDTH, view, window, cx);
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
            prompt: Some(say("settings.folder.pick").into()),
        });

        cx.spawn_in(window, async move |this, cx| {
            let answer = chosen
                .await
                .map(|chosen| chosen.map(Option::unwrap_or_default));

            let Some(chosen) = chosen_path(answer, "settings.folder.no_picker") else {
                return;
            };

            // Once the settings are closed, there is nobody to choose anything for.
            let _ = this.update(cx, |this, cx| this.take_folder(chosen, cx));
        })
        .detach();
    }

    /// Keep everything in the folder that was chosen, or say why none could be.
    fn take_folder(&mut self, chosen: Result<PathBuf, String>, cx: &mut Context<Self>) {
        match chosen {
            Ok(folder) => self.move_to(Place::Folder(folder), cx),
            Err(error) => {
                self.no_picker = Some(error.into());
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

            choice(id, say(name), chosen, true, cx)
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
                    Appearance::Light => window.child(light.draw(cx)),
                    Appearance::Dark => window.child(dark.draw(cx)),
                    // Half of each, as it can be either.
                    Appearance::System => window.relative().child(light.draw(cx)).child(
                        div()
                            .id("dark-half")
                            .test_support()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .inset_e(px(0.), cx)
                            .w(PREVIEW.0 / 2.)
                            .overflow_hidden()
                            .child(
                                div()
                                    .id("dark-whole")
                                    .test_support()
                                    .w(PREVIEW.0)
                                    .ms(-PREVIEW.0 / 2., cx)
                                    .child(dark.draw(cx)),
                            ),
                    ),
                })
                .child(
                    h_flex()
                        .pt_2()
                        .gap_2()
                        .text_sm()
                        .child(dot(chosen, cx))
                        .child(say(name)),
                )
                .on_click(cx.listener(move |_, _, window, cx| {
                    Settings::update(cx, |settings| settings.appearance = it);
                    apply_appearance(window, cx);
                    cx.notify();
                }))
                .test_support()
        });

        v_flex()
            .gap_2()
            .child(div().font_semibold().child(say("settings.appearance")))
            .child(h_flex().gap_3().children(cards))
    }

    /// The language of the window. That of the system is named, for it to be known which it is.
    fn render_language(cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = Settings::get(cx).language;
        let spoken = spoken_language().name();
        let name = if chosen.is_none() {
            say_with("settings.language.system", &[("language", &spoken)])
        } else {
            spoken.to_owned()
        };

        h_flex()
            .justify_between()
            .child(div().font_semibold().child(say("settings.language")))
            .child(named_choice_button(
                "language",
                say("settings.language"),
                name,
                &LANGUAGES,
                chosen,
                |_: &mut Self, language, cx| {
                    Settings::update(cx, |settings| settings.language = language);
                    apply_language(cx);
                },
                cx,
            ))
    }

    /// Where everything is kept, and where else it can be.
    fn render_places(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let files = self.files.read(cx);
        let place = files.storage().place().clone();
        let can = !files.is_moving();
        let in_folder = matches!(place, Place::Folder(_));

        section(say("settings.files"), Some(say("settings.files.text")), cx).child(
            group(cx)
                .child(
                    Self::render_place(
                        "place-program",
                        say("settings.program"),
                        say("settings.program.text"),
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
                        say("settings.profile"),
                        say("settings.profile.text"),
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
                        say("settings.folder"),
                        say("settings.folder.text"),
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
                                .label(say("settings.folder.change"))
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
            .flex_row_dir(cx)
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
            say("settings.moving").into()
        } else {
            path_text(storage.folder())
        };
        let whole = state.clone();

        let wrong: Option<SharedString> = self
            .no_picker
            .clone()
            .or_else(|| files.error_text().map(Into::into))
            .or_else(|| files.problem_text().map(Into::into))
            .filter(|_| !is_moving);

        v_flex()
            .gap_1()
            .px_4()
            .py_1p5()
            .text_xs()
            .children(wrong.map(|wrong| long("files-problem", wrong).text_color(theme.danger)))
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
                        // A long path does not push out of sight what comes below.
                        spoken("files-state", state)
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_ellipsis_middle()
                            .tooltip(move |window, cx| {
                                Tooltip::new(whole.clone()).build(window, cx)
                            }),
                    ),
            )
    }
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("settings-view")
            .text_start(cx)
            .gap_4()
            .child(Self::render_appearance(cx))
            .child(Self::render_language(cx))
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
    fn draw(&self, cx: &App) -> Div {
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
                            .border_s(px(1.), cx)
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
            .label(say_with("settings.newer", &[("version", &version)]))
            .on_click(|_, _, cx| cx.open_url(DOWNLOAD))
    });

    section(say("settings.about"), None, cx).child(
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
                                    .child(say("settings.made_by"))
                                    .child(
                                        div().id("author").test_support().child(
                                            Link::new("author-link")
                                                .href("https://ouss.es")
                                                .child("Oussama Essamadi"),
                                        ),
                                    ),
                            )
                            .child(
                                // In a row it is as wide as its text, and so is the line under it.
                                h_flex().text_xs().child(
                                    div().id("disclaimer").test_support().child(
                                        Link::new("disclaimer-link")
                                            .href(DISCLAIMER)
                                            .child(say("risk.link")),
                                    ),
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
                                say("settings.tip"),
                                IconName::Coffee,
                                "https://to.ouss.es/tip",
                            ))
                            .child(link_button(
                                "sponsor",
                                say("settings.sponsor"),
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
        .label(say("settings.updates"))
        .tooltip(say("settings.updates.about"))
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
        .gap_2()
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
    use std::time::{Duration, Instant};

    use gpui_kit::TestAppContext;
    use samrr_storage::Homes;
    use tempfile::tempdir;

    use super::*;

    #[gpui_kit::test]
    fn says_why_no_folder_could_be_chosen_until_one_is(cx: &mut TestAppContext) {
        // Files are moved outside of what the clock of the test knows about.
        cx.executor().allow_parking();
        let computer = tempdir().unwrap();
        let program = computer.path().join("app");
        std::fs::create_dir(&program).unwrap();
        let homes = Homes {
            program: Some(program),
            config: None,
            cache: None,
        };
        cx.update(|cx| Files::init(homes, false, cx));
        let settings = cx.update(|cx| cx.new(SettingsView::new));

        settings.update(cx, |settings, cx| {
            settings.take_folder(Err("There is no picker".to_owned()), cx);
            assert_eq!(settings.no_picker.as_deref(), Some("There is no picker"));
            assert!(!settings.files.read(cx).is_moving());

            settings.take_folder(Ok(computer.path().to_owned()), cx);
            assert_eq!(settings.no_picker, None);
            assert!(settings.files.read(cx).is_moving());
        });

        let started = Instant::now();
        while settings.read_with(cx, |settings, cx| settings.files.read(cx).is_moving()) {
            assert!(started.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(5));
            cx.run_until_parked();
        }

        settings.read_with(cx, |settings, cx| {
            let folder = Place::Folder(computer.path().to_owned());
            assert_eq!(*settings.files.read(cx).storage().place(), folder);
        });
    }
}
