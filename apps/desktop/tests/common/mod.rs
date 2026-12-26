//! The window, opened on a Steam that is not there, for a test to use as a player would.

use std::future::Future as _;
use std::pin::pin;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::{Duration, Instant};

use gpui_kit::component::WindowExt;
use gpui_kit::test::{ElementSnapshot, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Background, ElementId, Entity, Hsla,
    InteractiveElement as _, IntoElement, Modifiers, ParentElement as _, Render, ScrollDelta,
    Styled as _, Task, TestAppContext, Window, WindowOptions, div, point, px, size,
};
use samrr_agent::Agent;
use samrr_desktop::{Connector, Files, GameView, MainView, Setup, open_main_window, setup};
use samrr_fake_steam::{FakeAchievement, FakeApp, FakeStat, FakeStatValue, FakeSteam};
use samrr_storage::Homes;
use tempfile::TempDir;

/// How long something that happens is waited for.
const PATIENT: Duration = Duration::from_secs(20);

/// A game with a bit of everything.
pub const KEEP: u32 = 10;

/// Another game.
pub const TIDE: u32 = 20;

/// A game with no achievements and no statistics.
pub const EMPTY: u32 = 50;

/// A game that is owned but that the client says nothing about.
pub const UNLISTED: u32 = 40;

/// The apps of the tests.
pub fn apps() -> Vec<FakeApp> {
    vec![
        FakeApp::game(KEEP, "Lantern Keep")
            .with_achievement(FakeAchievement::new("LAMP", "First light", "Light a lamp"))
            .with_achievement(FakeAchievement::new("DONE", "Done", "").unlocked(12_345))
            .with_achievement(FakeAchievement::new("SECRET", "Secret", "Find it").hidden())
            .with_achievement(FakeAchievement::new("GUARDED", "Guarded", "").protected())
            .with_stat(
                FakeStat::new("Lamps", "Lamps lit", FakeStatValue::Integer(3)).between(0, 100),
            )
            .with_stat(FakeStat::new("Rank", "Rank", FakeStatValue::Integer(9)).protected()),
        FakeApp::game(TIDE, "Tidebreaker").with_achievement(FakeAchievement::new(
            "SAIL",
            "Set sail",
            "Leave the harbor",
        )),
        FakeApp::game(30, "Lantern Keep Demo")
            .of_kind("Demo")
            .with_achievement(FakeAchievement::new("TRY", "Try it", "")),
        FakeApp::game(EMPTY, "Lantern Keep Server"),
    ]
}

/// A computer with nothing on it but the folder of the program.
pub fn new_computer() -> TempDir {
    let computer = tempfile::tempdir().unwrap();
    std::fs::create_dir(computer.path().join("app")).unwrap();

    computer
}

/// A computer on which Samrr was opened before, by somebody who understood the risk.
pub fn computer() -> TempDir {
    let computer = new_computer();
    let folder = computer.path().join("app/samrr-data");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("settings.json"), r#"{ "understood": true }"#).unwrap();

    computer
}

/// The folders of the program and of the user on a computer.
pub fn homes(computer: &TempDir) -> Homes {
    Homes {
        program: Some(computer.path().join("app")),
        config: Some(computer.path().join("home/config")),
        cache: Some(computer.path().join("home/cache")),
    }
}

/// The window, and the Steam it was opened on.
pub struct Samrr<'a> {
    pub cx: &'a mut TestAppContext,
    pub main: Entity<MainView>,
    pub computer: TempDir,
    window: AnyWindowHandle,

    /// How many agents were started.
    started: Arc<AtomicUsize>,

    /// Keeps the folder of the Steam for as long as the window is open.
    _steam: FakeSteam,
}

impl<'a> Samrr<'a> {
    /// Open the window on a Steam with the apps of the tests, and wait for the library.
    pub fn open(cx: &'a mut TestAppContext) -> Self {
        Self::open_on(cx, FakeSteam::new(&apps()), computer())
    }

    /// Open the window on `steam`, as a program of `computer`, and wait until Steam answered.
    pub fn open_on(cx: &'a mut TestAppContext, steam: FakeSteam, computer: TempDir) -> Self {
        Self::open_as(cx, steam, computer, None, None)
    }

    /// Open the window as before, and have it look for a newer Samrr at an address.
    pub fn open_asking(
        cx: &'a mut TestAppContext,
        steam: FakeSteam,
        computer: TempDir,
        releases: String,
    ) -> Self {
        Self::open_as(cx, steam, computer, Some(releases), None)
    }

    /// Open the window as before, where the system speaks a language.
    pub fn open_in(cx: &'a mut TestAppContext, language: &str, steam: FakeSteam) -> Self {
        Self::open_as(cx, steam, computer(), None, Some(language.to_owned()))
    }

    /// Open the window as all of this says.
    fn open_as(
        cx: &'a mut TestAppContext,
        steam: FakeSteam,
        computer: TempDir,
        releases: Option<String>,
        language: Option<String>,
    ) -> Self {
        // Agents are programs of their own, which the clock of the test knows nothing about.
        cx.executor().allow_parking();

        let environment = steam.environment();
        let started = Arc::new(AtomicUsize::new(0));
        let counter = started.clone();
        let connector = Connector::new(move |app_id| {
            counter.fetch_add(1, Ordering::Relaxed);
            let mut command = Command::new(env!("CARGO_BIN_EXE_samrr"));
            command.arg("--steam-agent").envs(environment.clone());

            Agent::start(command, app_id)
        });

        cx.update(|cx| {
            setup(
                Setup {
                    connector,
                    homes: homes(&computer),
                    // No test reaches for the servers of Steam.
                    downloads: false,
                    language,
                    releases,
                },
                cx,
            );
        });

        let opening = cx.update(open_main_window);
        cx.run_until_parked();
        let (window, main) = finished(opening).unwrap();
        let mut samrr = Self {
            cx,
            main,
            computer,
            window,
            started,
            _steam: steam,
        };

        // The one a player looks at has the focus of the system.
        samrr.act(|window, _| window.activate_window());
        samrr.wait_until(|main, cx| !main.library().read(cx).is_loading());
        samrr
    }

    /// Use the window.
    pub fn act<T>(&mut self, act: impl FnOnce(&mut Window, &mut App) -> T) -> T {
        let done = self
            .cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                act(window, cx)
            })
            .unwrap();
        self.cx.run_until_parked();

        done
    }

    /// Click what is called `id`.
    pub fn click(&mut self, id: impl Into<ElementId>) {
        self.act(|window, cx| window.click(id, cx));
    }

    /// Press a key. What is pressed with Control is pressed with Command on a Mac.
    pub fn press(&mut self, key: &str) {
        self.act(|window, cx| window.press(&on_this_system(key), cx));
    }

    /// Click what is called `id` and look at the window as it is drawn then, before Steam can have
    /// answered.
    pub fn click_and_look<T>(
        &mut self,
        id: impl Into<ElementId>,
        look: impl FnOnce(&Window) -> T,
    ) -> T {
        self.act(|window, cx| {
            window.click(id, cx);
            window.render_frame(cx);

            look(window)
        })
    }

    /// Click what is called `id` and press a key, before anything comes of the click.
    pub fn click_and_press(&mut self, id: impl Into<ElementId>, key: &str) {
        self.act(|window, cx| {
            window.click(id, cx);
            window.press(&on_this_system(key), cx);
        });
    }

    /// Hold a key, which presses it over and over before anything comes of it.
    pub fn hold(&mut self, key: &str) {
        self.act(|window, cx| {
            for _ in 0..3 {
                window.press(&on_this_system(key), cx);
            }
        });
    }

    /// Write a text where the focus is.
    pub fn write(&mut self, text: &str) {
        self.act(|window, cx| window.input(text, cx));
    }

    /// Write something in place of what a statistic is at.
    pub fn write_stat(&mut self, place: usize, text: &str) {
        self.click(("stat-value", place));
        self.press("ctrl-a");
        self.write(text);
    }

    /// Whether the pointer reaches what is behind the window through what is called `id`.
    ///
    /// Windows asks this of the title bar before a click: where the part the window is dragged
    /// by is reached, it drags the window, and nothing in front of that part is ever clicked.
    pub fn is_reached_through(&mut self, id: impl Into<ElementId>) -> bool {
        let main = self.main.clone();
        let opening = self.cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
                cx.new(|_| Behind {
                    main,
                    reached: false,
                })
            })
        });
        self.cx.run_until_parked();
        let (window, behind) = finished(opening).unwrap();

        // Only scrolling asks for everything the pointer reaches, as Windows does.
        self.cx
            .update_window(window, |_, window, cx| {
                window.render_frame(cx);
                window.scroll(id, ScrollDelta::Lines(point(0., 1.)), cx);
                window.remove_window();
            })
            .unwrap();

        behind.read_with(self.cx, |behind, _| behind.reached)
    }

    /// Whether what is called `id` is in the window.
    pub fn is_there(&mut self, id: impl Into<ElementId>) -> bool {
        self.act(|window, _| window.try_find(id).is_some())
    }

    /// What is called `id`, as somebody who does not see the window is told about it.
    pub fn find(&mut self, id: impl Into<ElementId>) -> ElementSnapshot {
        self.act(|window, _| window.find(id))
    }

    /// What is said by `label`, in the same way.
    pub fn find_label(&mut self, label: &str) -> ElementSnapshot {
        use gpui_kit::test::TestQueryExt as _;

        self.act(|window, _| window.find_by_label(label))
    }

    /// The text that is called `id`, as it is read out.
    pub fn text(&mut self, id: impl Into<ElementId>) -> String {
        self.find(id).value().unwrap().to_owned()
    }

    /// Whether something in the window says `part`, to who sees it or to who does not.
    pub fn says(&mut self, part: &str) -> bool {
        use gpui_kit::base::test_support::texts;
        use gpui_kit::test::TestQueryExt as _;

        self.act(|window, _| {
            texts(window).iter().any(|it| it.text().contains(part))
                || window
                    .elements()
                    .iter()
                    .flat_map(|it| [it.label(), it.value(), it.description()])
                    .flatten()
                    .any(|text| text.contains(part))
        })
    }

    /// The colors of the surfaces and the borders that what is called `id` is drawn with.
    pub fn colors(&mut self, id: impl Into<ElementId>) -> Vec<(Background, Hsla)> {
        self.act(|window, _| {
            // What is drawn is brought to whole pixels of the screen, so it may reach over a bit.
            let place = window.find(id).bounds().dilate(px(1.));
            let place = place.scale(window.scale_factor());

            window
                .painted_quads()
                .into_iter()
                .filter(|quad| quad.bounds.is_contained_within(&place))
                .map(|quad| (quad.background, quad.border_color))
                .collect()
        })
    }

    /// Click what is said by `label`, such as an answer of a dialog or an item of a menu.
    pub fn click_label(&mut self, label: &str) {
        use gpui_kit::test::TestQueryExt as _;

        let place = self.act(|window, _| window.find_by_label(label).bounds().center());

        self.click_at(place.x.into(), place.y.into());
    }

    /// Click a place in the window, counted in pixels from its left and its top.
    pub fn click_at(&mut self, left: f32, top: f32) {
        use gpui_kit::MouseButton;
        use gpui_kit::test::TestEventExt as _;

        self.act(|window, cx| {
            let place = point(px(left), px(top));

            window.pointer_move(place, None, cx);
            window.pointer_down(place, MouseButton::Left, cx);
            window.pointer_up(place, MouseButton::Left, cx);
        });
    }

    /// Whether something is open over the window that waits for an answer.
    pub fn is_asked(&mut self) -> bool {
        self.act(WindowExt::has_active_dialog)
    }

    /// How many things the window says in its corner.
    pub fn notifications(&mut self) -> usize {
        self.act(|window, cx| window.notifications(cx).len())
    }

    /// Wait until something is as `ready` says, or say that `what` is.
    fn wait_for(&mut self, what: &str, ready: impl Fn(&mut Self) -> bool) {
        let started = Instant::now();

        while !ready(self) {
            assert!(started.elapsed() < PATIENT, "{what}");
            thread::sleep(Duration::from_millis(5));
            self.cx.run_until_parked();
        }
    }

    /// Wait until the window is gone.
    pub fn wait_until_closed(&mut self) {
        self.wait_for("the window stayed open", |samrr| !samrr.is_open());
    }

    /// Choose something from the menu of the game that is open.
    pub fn choose(&mut self, label: &str) {
        self.click("more");
        self.click_label(label);
    }

    /// Look at the window until it is as `ready` says.
    pub fn wait_until(&mut self, ready: impl Fn(&MainView, &App) -> bool) {
        let started = Instant::now();

        loop {
            self.act(|_, _| ());

            if self.main.read_with(self.cx, |main, cx| ready(main, cx)) {
                return;
            }

            assert!(
                started.elapsed() < PATIENT,
                "what was waited for did not happen"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Whether the window is still there.
    pub fn is_open(&mut self) -> bool {
        self.cx.windows().contains(&self.window)
    }

    /// Choose a game in place of the one that is open, without waiting for it.
    pub fn switch_to(&mut self, app_id: u32) {
        self.click("switch-game");
        self.click(("app", app_id));
    }

    /// Select the achievements at some places, and unlock those that are locked.
    pub fn unlock(&mut self, places: &[usize]) {
        self.select(places);
        self.click("unlock");
    }

    /// Select the achievements at some places, and lock those that are unlocked.
    pub fn lock(&mut self, places: &[usize]) {
        self.select(places);
        self.click("lock");
    }

    /// Click the rows of the achievements at some places.
    pub fn select(&mut self, places: &[usize]) {
        for place in places {
            self.click(("achievement", *place));
        }
    }

    /// Make the window as wide and as high as that, in pixels.
    pub fn resize(&mut self, width: f32, height: f32) {
        self.cx
            .simulate_window_resize(self.window, size(px(width), px(height)));
        self.act(|window, cx| window.draw(cx).clear(cx));
    }

    /// Where what is called `id` starts and ends, from left to right, in pixels.
    pub fn sides(&mut self, id: impl Into<ElementId>) -> (f32, f32) {
        self.act(|window, _| {
            let place = window.find(id).bounds();

            (place.left().into(), place.right().into())
        })
    }

    /// Click what is called `id` while Shift is held.
    pub fn shift_click(&mut self, id: impl Into<ElementId>) {
        self.act(|window, cx| window.click_with_modifiers(id, Modifiers::shift(), cx));
    }

    /// Open a game from the library, and wait for it.
    pub fn open_game(&mut self, app_id: u32) {
        self.click(("app", app_id));
        self.wait_for_game(app_id);
    }

    /// Wait until a game is open and Steam is not asked for anything.
    pub fn wait_for_game(&mut self, app_id: u32) {
        self.wait_until(|main, cx| {
            main.game().is_some_and(|game| {
                let game = game.read(cx);

                game.app().id == app_id && !game.is_busy()
            })
        });
    }

    /// Look at the game that is open.
    pub fn game<T>(&mut self, look: impl FnOnce(&GameView) -> T) -> T {
        self.main
            .read_with(self.cx, |main, cx| look(main.game().unwrap().read(cx)))
    }

    /// Let a second pass, in which whatever moves on the screen comes to rest.
    pub fn let_time_pass(&mut self) {
        self.act(|_, _| ());
        self.cx.executor().advance_clock(Duration::from_secs(1));
        self.act(|_, _| ());
    }

    /// Rest the pointer on what is called `id`, and tell whether that brings something up.
    pub fn hover(&mut self, id: impl Into<ElementId>) -> bool {
        let quads = |samrr: &mut Self| samrr.act(|window, _| window.painted_quads().len());

        let id = id.into();
        self.act(|window, cx| window.hover(id, cx));
        let before = quads(self);
        self.let_time_pass();

        quads(self) > before
    }

    /// Whether the window lets the system close it.
    pub fn may_be_closed(&mut self) -> bool {
        let window = self.window;

        gpui_kit::VisualTestContext::from_window(window, self.cx).simulate_close()
    }

    /// How many agents were started, by now.
    pub fn started(&self) -> usize {
        self.started.load(Ordering::Relaxed)
    }

    /// The address that was opened last.
    pub fn opened(&self) -> Option<String> {
        self.cx.opened_url()
    }

    /// Answer the question for a folder that the system asks, with one or with never mind.
    pub fn answer_folder(&mut self, folder: Option<std::path::PathBuf>) {
        assert!(self.cx.did_prompt_for_paths());

        self.cx
            .simulate_path_prompt_response(|_| folder.map(|folder| vec![folder]));
        self.cx.run_until_parked();
    }

    /// Answer the question of the system where to save a file, with a place or with never mind.
    pub fn answer_new_file(&mut self, file: Option<std::path::PathBuf>) {
        assert!(self.cx.did_prompt_for_new_path());

        self.cx.simulate_new_path_selection(|_| file);
        self.cx.run_until_parked();
    }

    /// Wait until what is called `id` is there.
    pub fn wait_until_there(&mut self, id: &'static str) {
        self.wait_for(&format!("{id} is not there"), |samrr| samrr.is_there(id));
    }

    /// Wait until the window says so many things in its corner.
    pub fn wait_for_notifications(&mut self, count: usize) {
        self.wait_for("nothing is said", |samrr| samrr.notifications() >= count);
    }

    /// Wait until everything Samrr saves is where it is to be.
    pub fn wait_until_moved(&mut self) {
        self.wait_until(|_, cx| !Files::global(cx).read(cx).is_moving());
    }

    /// What a file of the computer says.
    pub fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.computer.path().join(path)).unwrap()
    }

    /// Whether there is something at a path of the computer.
    pub fn exists(&self, path: &str) -> bool {
        self.computer.path().join(path).exists()
    }

    /// The names of the apps that are shown.
    pub fn shown(&mut self) -> Vec<String> {
        self.main.read_with(self.cx, |main, cx| {
            main.library()
                .read(cx)
                .shown()
                .iter()
                .map(|app| app.name.clone())
                .collect()
        })
    }

    /// Whether a game is open.
    pub fn is_a_game_open(&mut self) -> bool {
        self.main
            .read_with(self.cx, |main, _| main.game().is_some())
    }

    /// Whether the achievement at a place of the open game is unlocked in Steam.
    pub fn is_unlocked_in_steam(&mut self, place: usize) -> bool {
        self.game(|game| game.editor().unwrap().game().achievements[place].unlocked)
    }
}

/// A key as it is on this system.
fn on_this_system(key: &str) -> String {
    if cfg!(target_os = "macos") {
        key.replace("ctrl-", "cmd-")
    } else {
        key.to_owned()
    }
}

/// Something behind the whole window, that knows whether the pointer reached it.
struct Behind {
    main: Entity<MainView>,
    reached: bool,
}

impl Render for Behind {
    fn render(&mut self, _: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .on_scroll(cx.listener(|this, _, _, _| this.reached = true))
            .child(self.main.clone())
    }
}

/// What a task that is finished came to.
fn finished<T: 'static>(task: Task<T>) -> T {
    match pin!(task)
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(done) => done,
        Poll::Pending => panic!("the window did not open"),
    }
}
