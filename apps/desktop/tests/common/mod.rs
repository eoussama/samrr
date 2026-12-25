//! The window, opened on a Steam that is not there, for a test to use as a player would.

use std::future::Future as _;
use std::pin::pin;
use std::process::Command;
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::{Duration, Instant};

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, ElementId, Entity, Task, TestAppContext, Window,
};
use samrr_agent::Agent;
use samrr_desktop::{Connector, GameView, MainView, Setup, open_main_window, setup};
use samrr_fake_steam::{FakeAchievement, FakeApp, FakeStat, FakeStatValue, FakeSteam};
use tempfile::TempDir;

/// How long something that happens is waited for.
const PATIENT: Duration = Duration::from_secs(20);

/// A game with a bit of everything.
pub const KEEP: u32 = 10;

/// Another game.
pub const TIDE: u32 = 20;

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
        FakeApp::game(30, "Lantern Keep Demo").of_kind("Demo"),
    ]
}

/// The window, and the Steam it was opened on.
pub struct Samrr<'a> {
    pub cx: &'a mut TestAppContext,
    pub main: Entity<MainView>,
    pub settings: TempDir,
    window: AnyWindowHandle,

    /// Keeps the folder of the Steam for as long as the window is open.
    _steam: FakeSteam,
}

impl<'a> Samrr<'a> {
    /// Open the window on a Steam with the apps of the tests, and wait for the library.
    pub fn open(cx: &'a mut TestAppContext) -> Self {
        Self::open_on(cx, FakeSteam::new(&apps()), tempfile::tempdir().unwrap())
    }

    /// Open the window on `steam`, with the settings in a folder, and wait until Steam
    /// answered.
    pub fn open_on(cx: &'a mut TestAppContext, steam: FakeSteam, settings: TempDir) -> Self {
        // Agents are programs of their own, which the clock of the test knows nothing about.
        cx.executor().allow_parking();

        let environment = steam.environment();
        let connector = Connector::new(move |app_id| {
            let mut command = Command::new(env!("CARGO_BIN_EXE_samrr"));
            command.arg("--steam-agent").envs(environment.clone());

            Agent::start(command, app_id)
        });

        cx.update(|cx| {
            setup(
                Setup {
                    connector,
                    settings: Some(settings.path().join("settings.json")),
                    // No test reaches for the servers of Steam.
                    pictures: None,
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
            settings,
            window,
            _steam: steam,
        };

        samrr.wait_until(|main, cx| {
            let library = main.library().read(cx);

            library.failure().is_some() || !library.shown(cx).is_empty()
        });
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

    /// Press a key.
    pub fn press(&mut self, key: &str) {
        self.act(|window, cx| window.press(key, cx));
    }

    /// Write a text where the focus is.
    pub fn write(&mut self, text: &str) {
        self.act(|window, cx| window.input(text, cx));
    }

    /// Whether what is called `id` is in the window.
    pub fn is_there(&mut self, id: impl Into<ElementId>) -> bool {
        self.act(|window, _| window.try_find(id).is_some())
    }

    /// Click what is said by `label`, such as an answer of a dialog or an item of a menu.
    pub fn click_label(&mut self, label: &str) {
        use gpui_kit::MouseButton;
        use gpui_kit::test::{TestEventExt as _, TestQueryExt as _};

        self.act(|window, cx| {
            let place = window.find_by_label(label).bounds().center();

            window.pointer_move(place, None, cx);
            window.pointer_down(place, MouseButton::Left, cx);
            window.pointer_up(place, MouseButton::Left, cx);
        });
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

    /// The names of the apps that are shown.
    pub fn shown(&mut self) -> Vec<String> {
        self.main.read_with(self.cx, |main, cx| {
            main.library()
                .read(cx)
                .shown(cx)
                .iter()
                .map(|app| app.name.clone())
                .collect()
        })
    }

    /// Whether the achievement at a place of the open game is unlocked in Steam.
    pub fn is_unlocked_in_steam(&mut self, place: usize) -> bool {
        self.game(|game| game.editor().unwrap().game().achievements[place].unlocked)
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
