//! What a player does in the window, and what comes of it in Steam.

mod common;

use std::env::consts;
use std::fs;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use common::{KEEP, Samrr, TIDE, UNLISTED, apps, computer, new_computer};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{MouseButton, NavigationDirection, TestAppContext, point, px};
use samrr_agent::AgentErrorKind;
use samrr_core::StatValue;
use samrr_desktop::{Files, GameView, Language, Settings};
use samrr_fake_steam::{FakeAchievement, FakeApp, FakeDetails, FakeStat, FakeStatValue, FakeSteam};

/// The key that goes back.
const BACK: &str = if cfg!(target_os = "macos") {
    "cmd-["
} else {
    "alt-left"
};

/// Every button of the bar at the top of the window, from left to right.
const BAR: [&str; 6] = [
    "back",
    "switch-game",
    "reload-game",
    "show-in-steam",
    "more",
    "settings",
];

#[gpui_kit::test]
fn shows_the_games_and_searches_them(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);

    assert_eq!(samrr.shown(), ["Lantern Keep", "Tidebreaker"]);

    samrr.press("ctrl-k");
    samrr.write("tide");
    assert_eq!(samrr.shown(), ["Tidebreaker"]);

    samrr.press("enter");
    samrr.wait_for_game(TIDE);
}

#[gpui_kit::test]
fn finds_nothing_without_a_fuss(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);

    samrr.press("ctrl-k");
    samrr.write("nothing like it");
    samrr.press("enter");

    assert_eq!(samrr.shown().len(), 0);
    assert!(!samrr.is_there("look-for"));
    assert!(!samrr.is_there("show-unmanageable"));
    assert!(samrr.says("No app that is shown has this in its name."));

    // A number the library has is found in it, and one it has not can be asked for.
    samrr.press("ctrl-a");
    samrr.write("20");
    assert_eq!(samrr.shown(), ["Tidebreaker"]);
    samrr.write("7");
    assert!(samrr.is_there("look-for"));

    samrr.press("enter");
    samrr.wait_until(|main, cx| main.library().read(cx).not_found().is_some());
    assert!(!samrr.is_there("look-for"));
}

#[gpui_kit::test]
fn the_achievements_are_searched_and_chosen_by_status(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    samrr.press("ctrl-f");
    samrr.write("nothing like it");
    assert!(!samrr.is_there(("achievement", 0_usize)));
    assert!(samrr.is_there("no-match"));

    samrr.press("ctrl-a");
    samrr.press("backspace");
    samrr.click("status");
    samrr.click_label("Unlocked");
    assert!(samrr.is_there(("achievement", 1_usize)));
    assert!(!samrr.is_there(("achievement", 0_usize)));
    // The button says what is chosen, and so does the menu.
    let status = samrr.find("status");
    assert_eq!(status.label(), Some("Which are shown: Unlocked"));
    samrr.click("status");
    let chosen: Vec<_> = ["All", "Unlocked", "Locked"]
        .map(|name| samrr.find_label(name).checked())
        .into();
    assert_eq!(chosen, [None, Some(true), None]);
}

#[gpui_kit::test]
fn opens_an_app_by_its_number_when_the_list_does_not_have_it(cx: &mut TestAppContext) {
    let steam = FakeSteam::new(&apps());
    tell_client(steam.install().root(), |said| {
        format!("{said}app\t{UNLISTED}\ndata\t{UNLISTED}\tname\tOld one\n")
    });

    let mut samrr = Samrr::open_on(cx, steam, computer());

    samrr.press("ctrl-k");
    samrr.write("40");
    assert_eq!(samrr.shown().len(), 0);

    samrr.click("look-for");
    samrr.wait_for_game(UNLISTED);

    assert_eq!(samrr.game(|game| game.app().name.clone()), "Old one");
    assert_eq!(
        samrr.game(|game| game.error().map(|error| error.kind)),
        Some(AgentErrorKind::NothingToManage),
    );
    assert!(samrr.says("Old one has no achievements and no statistics."));
}

#[gpui_kit::test]
fn an_answer_that_comes_too_late_opens_nothing(cx: &mut TestAppContext) {
    let steam = FakeSteam::new(&apps());
    let mut samrr = Samrr::open_on(cx, steam, computer());

    // The answer cannot come before the search is given up again.
    samrr.write("999");
    let before = samrr.started();
    samrr.act(|window, cx| {
        window.press("enter", cx);
        window.press("escape", cx);
    });
    samrr.wait_until(|main, cx| !main.library().read(cx).is_asking());
    assert_eq!(samrr.started(), before + 1);

    assert!(!samrr.is_a_game_open());
    assert_eq!(
        samrr.main.read_with(samrr.cx, |main, cx| {
            main.library()
                .read(cx)
                .not_found()
                .map(|error| error.message.clone())
        }),
        None,
    );
}

#[gpui_kit::test]
fn selecting_changes_nothing_and_changing_stores_nothing(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    samrr.select(&[0, 2]);
    assert_eq!(samrr.game(unstored), 0);

    samrr.click("unlock");
    assert_eq!(samrr.game(unstored), 2);
    assert!(!samrr.is_unlocked_in_steam(0));

    samrr.click("store");
    samrr.wait_for_game(KEEP);

    assert!(samrr.is_unlocked_in_steam(0));
    assert!(samrr.is_unlocked_in_steam(2));
    assert_eq!(samrr.game(unstored), 0);
}

/// Whether unlocking and locking can be clicked, and whether the box over the achievements is
/// checked, half checked, or cannot be.
fn state(samrr: &mut Samrr) -> [bool; 5] {
    let shown = samrr.find("select-shown");

    [
        samrr.find("unlock").disabled() != Some(true),
        samrr.find("lock").disabled() != Some(true),
        shown.checked() == Some(true),
        shown.indeterminate() == Some(true),
        shown.disabled() == Some(true),
    ]
}

#[gpui_kit::test]
fn what_can_be_done_with_what_is_selected_is_shown(cx: &mut TestAppContext) {
    let steam = FakeSteam::new(&apps());
    let root = steam.install().root().to_owned();
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.open_game(KEEP);

    let is_said = |samrr: &mut Samrr, label: &str| {
        samrr.act(|window, _| window.try_find_by_label(label).is_some())
    };

    // The last one is protected, and does not let itself be selected.
    samrr.select(&[3]);
    assert_eq!(state(&mut samrr), [false, false, false, false, false]);
    assert_eq!(samrr.text("unlocked-count"), "1 of 4 unlocked");
    assert!(is_said(&mut samrr, "First light, locked"));
    assert!(is_said(&mut samrr, "Done, unlocked"));

    samrr.select(&[0]);
    assert_eq!(state(&mut samrr), [true, false, false, true, false]);
    assert!(is_said(&mut samrr, "First light, locked, selected"));

    samrr.select(&[1]);
    assert_eq!(state(&mut samrr), [true, true, false, true, false]);

    // These are all that can be.
    samrr.select(&[2]);
    assert_eq!(state(&mut samrr), [true, true, true, false, false]);

    // While Steam is asked, nothing is.
    hold(&root);
    samrr.press("ctrl-r");
    assert!(samrr.game(GameView::is_busy));
    assert_eq!(samrr.find("more").disabled(), Some(true));
    let busy = state(&mut samrr);
    assert_eq!([busy[0], busy[1], busy[4]], [false, false, true]);
    let_go(&root);
    samrr.wait_for_game(KEEP);

    // There is nothing to select where nothing is shown.
    samrr.press("ctrl-f");
    samrr.write("nothing like it");
    assert_eq!(state(&mut samrr), [false, false, false, false, true]);
}

#[gpui_kit::test]
fn unlocking_and_locking_are_never_the_same_click(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    // The first is locked and the second unlocked, and each button minds its own.
    samrr.unlock(&[0, 1]);
    assert_eq!(samrr.game(unstored), 1);
    assert!(samrr.game(|game| game.editor().unwrap().is_unlocked(1)));

    samrr.lock(&[1]);
    assert_eq!(samrr.game(unstored), 2);
}

#[gpui_kit::test]
fn losing_a_date_is_asked_about_and_nothing_else_is(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    assert_eq!(samrr.text("changes-title"), "No changes");
    assert_eq!(samrr.find("store").label(), Some("Store"));
    assert!(!samrr.is_there("discard"));

    samrr.lock(&[1]);
    assert_eq!(
        samrr.text(("store-warning", 0_usize)),
        "1 unlock date will be lost"
    );
    assert_eq!(samrr.text("changes-title"), "1 change not stored");
    assert_eq!(samrr.find("store").label(), Some("Store 1 change"));
    assert!(samrr.is_there("discard"));

    samrr.click("store");
    assert!(samrr.says("Locking Done erases the date it was unlocked, "));
    samrr.click_label("Cancel");
    assert!(samrr.is_unlocked_in_steam(1));
    assert_eq!(samrr.game(unstored), 1);

    samrr.click("store");
    samrr.click_label("Store and lose 1 date");
    samrr.wait_for_game(KEEP);
    assert!(!samrr.is_unlocked_in_steam(1));
}

#[gpui_kit::test]
fn no_key_loses_a_date(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.lock(&[1]);

    for key in ["enter", "escape"] {
        for elsewhere in [false, true] {
            samrr.press("ctrl-s");
            assert!(samrr.is_there("ok"));

            // A press on the bar at the top takes the focus away from the answers.
            if elsewhere {
                samrr.click_at(500., 12.);
            }
            samrr.press(key);
            samrr.let_time_pass();

            assert!(!samrr.is_there("ok"), "{key}");
            assert!(samrr.is_unlocked_in_steam(1), "{key}");
            assert_eq!(samrr.game(unstored), 1, "{key}");
        }
    }
}

#[gpui_kit::test]
fn what_was_stored_can_be_undone(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);
    samrr.click("store");
    samrr.wait_for_game(KEEP);
    assert!(samrr.is_unlocked_in_steam(0));
    assert_eq!(samrr.text("stored-text"), "1 change stored in Steam.");

    samrr.click("undo-stored");
    samrr.wait_for_game(KEEP);
    assert!(!samrr.is_unlocked_in_steam(0));
    assert!(!samrr.is_there("undo-stored"));

    // The way back is gone once something else is changed.
    samrr.unlock(&[0]);
    samrr.click("store");
    samrr.wait_for_game(KEEP);
    assert!(samrr.is_there("undo-stored"));
    samrr.unlock(&[2]);
    assert!(!samrr.is_there("undo-stored"));
}

#[gpui_kit::test]
fn each_change_can_be_taken_back_where_it_is_listed(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.unlock(&[0, 2]);
    samrr.lock(&[1]);

    samrr.click(("undo-achievement", 0_usize));
    assert_eq!(samrr.game(unstored), 2);

    samrr.click(("drop-achievement", 1_usize));
    assert_eq!(samrr.game(unstored), 1);
    assert!(!samrr.is_there(("drop-achievement", 1_usize)));

    samrr.click("discard");
    assert_eq!(samrr.game(unstored), 0);
}

#[gpui_kit::test]
fn a_click_with_shift_selects_up_to_it(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    // Upwards, which is all there are, and then down.
    samrr.click(("achievement", 2_usize));
    samrr.shift_click(("achievement", 0_usize));
    assert_eq!(state(&mut samrr), [true, true, true, false, false]);
    samrr.click("select-shown");

    samrr.click(("achievement", 0_usize));
    samrr.shift_click(("achievement", 3_usize));
    samrr.click("unlock");

    // The one in between is unlocked already, and the last one is protected.
    assert_eq!(samrr.game(unstored), 2);
    assert!(samrr.game(|game| game.editor().unwrap().is_unlocked(2)));
}

#[gpui_kit::test]
fn the_keyboard_is_enough(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);

    samrr.press("ctrl-k");
    samrr.write("keep");
    samrr.press("enter");
    samrr.wait_for_game(KEEP);

    samrr.unlock(&[0]);
    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);

    assert!(samrr.is_unlocked_in_steam(0));
}

#[gpui_kit::test]
fn a_protected_achievement_stays_as_it_is(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    samrr.unlock(&[3]);
    samrr.click("select-shown");
    samrr.click("unlock");

    assert_eq!(samrr.game(unstored), 2);
    assert!(!samrr.game(|game| game.editor().unwrap().is_achievement_changed(3)));
}

#[gpui_kit::test]
fn showing_what_a_hidden_achievement_takes_does_not_unlock_it(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    samrr.click(("reveal", 2_usize));

    assert!(!samrr.is_there(("reveal", 2_usize)));
    assert_eq!(samrr.game(unstored), 0);
}

#[gpui_kit::test]
fn nothing_is_done_to_what_is_out_of_sight(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.select(&[0]);

    samrr.press("ctrl-f");
    samrr.write("secret");
    samrr.click("select-shown");
    samrr.click("unlock");

    assert_eq!(samrr.game(unstored), 1);
    assert!(samrr.game(|game| game.editor().unwrap().is_unlocked(2)));
}

#[gpui_kit::test]
fn a_statistic_that_does_not_fit_is_left_out(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.click_label("Statistics");

    let note = |samrr: &mut Samrr, place: usize| samrr.text(("stat-note", place));
    assert_eq!(note(&mut samrr, 0), "0 to 100");
    assert_eq!(note(&mut samrr, 1), "Only the game's servers can change it");

    samrr.write_stat(0, "400");
    let wrong = note(&mut samrr, 0);
    assert!(wrong.starts_with(char::is_uppercase), "{wrong}");
    assert!(wrong.ends_with(". Not stored until it fits."), "{wrong}");
    assert!(samrr.is_there("discard"));
    assert_eq!(samrr.game(unstored), 0);
    let warning = samrr.text(("store-warning", 0_usize));
    assert_eq!(warning, "1 statistic does not fit");

    // Taking it back empties the field of it too.
    samrr.click(("undo-stat", 0_usize));
    assert!(!samrr.is_there(("store-warning", 0_usize)));

    samrr.write_stat(0, "40");
    assert_eq!(samrr.game(unstored), 1);
    assert!(samrr.is_there(("drop-stat", 0_usize)));
    assert_eq!(note(&mut samrr, 0), "Will change from 3");

    // The one that is protected has no field at all.
    assert!(!samrr.is_there(("stat-value", 1_usize)));

    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);

    assert_eq!(
        samrr.game(|game| game.editor().unwrap().game().stats[0].value),
        StatValue::Integer(40),
    );
}

#[gpui_kit::test]
fn leaving_a_game_with_changes_asks_first(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);

    samrr.switch_to(TIDE);
    assert!(samrr.says("1 change is not stored in Steam yet."));
    samrr.click_label("Keep editing");
    assert_eq!(samrr.game(|game| game.app().id), KEEP);
    assert_eq!(samrr.game(unstored), 1);

    samrr.switch_to(TIDE);
    samrr.click_label("Discard changes");
    samrr.wait_for_game(TIDE);
}

#[gpui_kit::test]
fn leaves_out_what_there_is_nothing_to_do_in(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    assert_eq!(samrr.shown(), ["Lantern Keep", "Tidebreaker"]);
    assert_eq!(samrr.text("library-count"), "2 of 4 apps");

    // Whoever looks for one is told why it is not there, and can have it shown.
    samrr.write("server");
    assert_eq!(samrr.shown(), [] as [&str; 0]);
    samrr.click("show-unmanageable");
    assert_eq!(samrr.shown(), ["Lantern Keep Server"]);

    samrr.press("escape");
    assert_eq!(
        samrr.shown(),
        ["Lantern Keep", "Lantern Keep Server", "Tidebreaker"],
    );
    assert!(
        samrr
            .read("app/samrr-data/settings.json")
            .contains("\"unmanageable\": true")
    );

    samrr.click("kind.demo");
    assert_eq!(samrr.text("library-count"), "4 apps");
    samrr.click("kind.demo");

    samrr.click("unmanageable");
    assert_eq!(samrr.shown(), ["Lantern Keep", "Tidebreaker"]);
}

#[gpui_kit::test]
fn goes_back_to_the_library(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    assert!(!samrr.is_there("back"));

    samrr.open_game(KEEP);
    samrr.click("back");
    assert!(!samrr.is_a_game_open());

    // The library is there to choose from again, by hand or by name.
    samrr.write("tide");
    samrr.press("enter");
    samrr.wait_for_game(TIDE);

    samrr.press(BACK);
    assert!(!samrr.is_a_game_open());
}

#[gpui_kit::test]
fn what_was_searched_for_is_still_there_after_a_game(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.write("tide");
    samrr.click(("app", TIDE));
    samrr.wait_for_game(TIDE);

    samrr.click("back");
    assert_eq!(samrr.shown(), ["Tidebreaker"]);
    assert_eq!(samrr.find("search-library").value(), Some("tide"));

    // What is searched for behind the name of a game is of no matter to it.
    samrr.open_game(TIDE);
    samrr.press("ctrl-k");
    assert_eq!(samrr.shown(), ["Lantern Keep", "Tidebreaker"]);
    samrr.write("lantern");
    samrr.press("enter");
    samrr.wait_for_game(KEEP);
    samrr.press(BACK);
    assert_eq!(samrr.shown(), ["Tidebreaker"]);

    // Whoever goes on writing goes on where they were.
    samrr.write("b");
    assert_eq!(samrr.find("search-library").value(), Some("tideb"));
    samrr.press("escape");
    assert_eq!(samrr.shown(), ["Lantern Keep", "Tidebreaker"]);
}

#[gpui_kit::test]
fn the_library_is_where_it_was_after_a_game(cx: &mut TestAppContext) {
    let games = (1..=80).map(|id| {
        FakeApp::game(id, &format!("Game {id:02}"))
            .with_achievement(FakeAchievement::new("A", "One", ""))
    });
    let steam = FakeSteam::new(&games.collect::<Vec<_>>());
    let mut samrr = Samrr::open_on(cx, steam, computer());

    for _ in 0..12 {
        samrr.press("down");
    }
    samrr.press("enter");
    samrr.wait_until(|main, cx| main.game().is_some_and(|game| !game.read(cx).is_busy()));
    let app_id = samrr.game(|game| game.app().id);
    assert!(app_id > 40, "{app_id}");

    // Going through the menu does not move it either.
    samrr.press("ctrl-k");
    samrr.press("down");
    samrr.press("escape");
    samrr.click("back");

    assert!(is_marked(&mut samrr, app_id));
    assert!(samrr.is_there(("app", app_id - 1)));
    assert!(!samrr.is_there(("app", 1_u32)));
}

#[gpui_kit::test]
fn what_is_found_is_in_sight_also_after_scrolling(cx: &mut TestAppContext) {
    let games = (1..=200).map(|id| {
        FakeApp::game(id, &format!("Game {id:03}"))
            .with_achievement(FakeAchievement::new("A", "One", ""))
    });
    let steam = FakeSteam::new(&games.collect::<Vec<_>>());
    let mut samrr = Samrr::open_on(cx, steam, computer());

    // On the page, and behind the name of a game.
    for _ in 0..2 {
        for _ in 0..30 {
            samrr.press("down");
        }
        assert!(!samrr.is_there(("app", 1_u32)));

        samrr.write("0");
        assert!(is_marked(&mut samrr, 1));

        samrr.press("escape");
        samrr.click(("app", 1_u32));
        samrr.wait_for_game(1);
        samrr.press("ctrl-k");
    }
}

#[gpui_kit::test]
fn the_arrow_keys_go_where_they_point_from_the_right_too(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open_in(cx, "ar", FakeSteam::new(&apps()));
    samrr.press("down");
    assert!(is_marked(&mut samrr, KEEP));
    let [keep, tide] = [KEEP, TIDE].map(|id| samrr.find(("app", id)).bounds());
    assert!(tide.right() <= keep.left());

    samrr.press("left");
    assert!(is_marked(&mut samrr, TIDE));
    samrr.press("right");
    assert!(is_marked(&mut samrr, KEEP));
}

#[gpui_kit::test]
fn the_bar_says_whose_window_it_is_where_nothing_else_does(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);

    assert_eq!(samrr.is_there("app-name"), !cfg!(target_os = "macos"));
}

#[gpui_kit::test]
fn going_back_with_changes_asks_first(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);

    samrr.click("back");
    samrr.click_label("Keep editing");
    assert_eq!(samrr.game(unstored), 1);

    samrr.click("back");
    samrr.click_label("Discard changes");
    assert!(!samrr.is_a_game_open());
}

/// Whether an app of the library is the one that Enter opens, which its color says.
fn is_marked(samrr: &mut Samrr, app_id: u32) -> bool {
    let accent = samrr.act(|_, cx| cx.theme().accent);

    samrr
        .colors(("app", app_id))
        .iter()
        .any(|(color, _)| *color == accent.into())
}

#[gpui_kit::test]
fn games_are_chosen_with_the_arrow_keys(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    assert!(samrr.is_there("playing-note"));

    // On the page they are beside each other, and the field that searches has the focus.
    samrr.press("down");
    assert!(is_marked(&mut samrr, KEEP));
    samrr.press("right");
    assert!(is_marked(&mut samrr, TIDE));
    assert!(!is_marked(&mut samrr, KEEP));
    samrr.press("enter");
    samrr.wait_for_game(TIDE);

    // In the menu they are under each other.
    assert!(!samrr.is_there("playing-note"));
    samrr.press("ctrl-k");
    assert!(!samrr.is_there("playing-note"));
    assert!(samrr.says("Lantern Keep"));
    assert!(!is_marked(&mut samrr, KEEP));
    samrr.press("down");
    assert!(is_marked(&mut samrr, KEEP));
    assert!(!is_marked(&mut samrr, TIDE));
    samrr.press("enter");
    samrr.wait_for_game(KEEP);

    // The same keys put the menu away.
    samrr.press("ctrl-k");
    assert!(samrr.is_there("search-library"));
    samrr.press("ctrl-k");
    assert!(!samrr.is_there("search-library"));
}

#[gpui_kit::test]
fn the_keys_work_after_the_library_was_put_away(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);

    samrr.press("ctrl-k");
    assert!(samrr.is_there("search-library"));
    samrr.press("escape");
    assert!(!samrr.is_there("search-library"));

    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);
    assert!(samrr.is_unlocked_in_steam(0));
}

#[gpui_kit::test]
fn another_game_is_found_from_the_keyboard(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    samrr.press("ctrl-k");
    samrr.write("tide");
    samrr.press("enter");
    samrr.wait_for_game(TIDE);

    // The library is put away, and whole again.
    assert!(!samrr.is_there("search-library"));
    assert_eq!(samrr.shown(), ["Lantern Keep", "Tidebreaker"]);
}

#[gpui_kit::test]
fn closing_with_changes_asks_first(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);

    samrr.press("ctrl-q");
    samrr.click_label("Keep editing");
    assert_eq!(samrr.game(unstored), 1);
    assert!(samrr.is_open());

    samrr.press("ctrl-q");
    samrr.click_label("Discard changes");
    assert!(!samrr.is_open());
}

#[gpui_kit::test]
fn the_settings_do_not_keep_the_window_open(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);

    // The question takes the place of the settings, whichever way the window is to be closed.
    samrr.press("ctrl-,");
    assert!(!samrr.may_be_closed());
    samrr.click_label("Keep editing");
    samrr.press("ctrl-,");
    samrr.press("ctrl-q");
    samrr.click_label("Keep editing");
    assert!(samrr.is_open());

    samrr.click(("undo-achievement", 0_usize));
    samrr.press("ctrl-,");
    samrr.press("ctrl-q");
    assert!(!samrr.is_open());
}

#[gpui_kit::test]
fn a_game_is_left_once_steam_has_stored_it(cx: &mut TestAppContext) {
    let steam = FakeSteam::new(&apps());
    let root = steam.install().root().to_owned();
    let state = root.join("state.txt");
    let mut said = fs::read_to_string(&state).unwrap();
    let mut stored = move || {
        let before = std::mem::replace(&mut said, fs::read_to_string(&state).unwrap());

        said != before
    };
    let mut samrr = Samrr::open_on(cx, steam, computer());

    // To the library, which is asked for twice and said once.
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);
    hold(&root);
    samrr.press("ctrl-s");
    samrr.click("back");
    samrr.click("back");
    assert!(samrr.is_a_game_open());
    assert_eq!(samrr.notifications(), 1);
    let_go(&root);
    samrr.wait_until(|main, _| main.game().is_none());
    assert!(stored());

    // To another game.
    samrr.open_game(KEEP);
    assert!(samrr.is_unlocked_in_steam(0));
    samrr.lock(&[0]);
    hold(&root);
    samrr.press("ctrl-s");
    samrr.click_label("Store and lose 1 date");
    samrr.switch_to(TIDE);
    assert_eq!(samrr.game(|game| game.app().id), KEEP);
    let_go(&root);
    samrr.wait_for_game(TIDE);
    assert!(stored());

    // And out of the window, after an undo as after anything else.
    samrr.unlock(&[0]);
    samrr.press("ctrl-s");
    samrr.wait_for_game(TIDE);
    assert!(stored());
    hold(&root);
    samrr.click("undo-stored");
    assert!(!samrr.may_be_closed());
    assert!(samrr.is_open());
    let_go(&root);
    samrr.wait_until_closed();
    assert!(stored());
}

#[gpui_kit::test]
fn a_game_is_not_left_when_something_went_wrong(cx: &mut TestAppContext) {
    let steam = FakeSteam::with_options(&apps(), &["refuse-store"]);
    let root = steam.install().root().to_owned();
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.open_game(KEEP);

    // The changes are still there, and what went wrong is said beside them.
    samrr.unlock(&[0]);
    hold(&root);
    samrr.press("ctrl-s");
    samrr.press("ctrl-q");
    let_go(&root);
    samrr.wait_for_game(KEEP);
    assert!(samrr.game(|game| game.error().is_some()));
    assert_eq!(samrr.game(unstored), 1);
    assert!(!samrr.is_there("ok"));

    // So is a reset that did not happen, with nothing left to store.
    samrr.click_label("Discard all");
    samrr.choose("Reset…");
    hold(&root);
    samrr.click_label("Reset statistics");
    assert_eq!(samrr.text("changes-title"), "Resetting in Steam…");
    samrr.click("back");
    let_go(&root);
    samrr.wait_for_game(KEEP);
    assert!(samrr.game(|game| game.error().is_some()));

    // And what Steam took back a part of.
    behave(&root);
    misbehave(&root, "reject-store");
    tell_client(&root, |said| format!("start\tanother\n{said}"));
    samrr.press("ctrl-r");
    samrr.wait_for_game(KEEP);
    samrr.press("ctrl-r");
    samrr.wait_for_game(KEEP);
    samrr.click_label("Statistics");
    samrr.write_stat(0, "40");
    hold(&root);
    samrr.press("ctrl-s");
    samrr.press("ctrl-q");
    let_go(&root);
    samrr.wait_for_game(KEEP);
    assert!(samrr.is_there("stored"));

    // Nothing is waited for any more, so the next time it closes.
    samrr.press("ctrl-q");
    assert!(!samrr.is_open());
}

#[gpui_kit::test]
fn the_window_closes_once_its_files_are_moved(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.click("kind.demo");
    let note = samrr.computer.path().join("app/samrr-location.json");

    // A folder is where the choice is to be written down, so nothing moves, and the window says so.
    fs::create_dir(&note).unwrap();
    samrr.click("settings");
    samrr.click_and_press("place-profile", "ctrl-q");
    samrr.wait_until_moved();
    assert!(samrr.is_open());
    assert_eq!(samrr.notifications(), 2);
    assert!(samrr.exists("app/samrr-data/settings.json"));
    samrr.let_time_pass();

    fs::remove_dir(note).unwrap();
    samrr.click("settings");
    samrr.click_and_press("place-profile", "ctrl-q");
    samrr.wait_until_closed();
    assert!(!samrr.cx.update(|cx| Files::global(cx).read(cx).is_moving()));
    assert!(samrr.read("home/config/settings.json").contains("demo"));
    assert!(!samrr.exists("app/samrr-data"));
}

#[gpui_kit::test]
fn closing_without_changes_asks_nothing(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    samrr.press("ctrl-q");

    assert!(!samrr.is_open());
}

#[gpui_kit::test]
fn the_keys_do_nothing_behind_a_dialog(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);
    samrr.switch_to(TIDE);

    samrr.press("ctrl-s");
    samrr.click_label("Keep editing");

    assert_eq!(samrr.game(unstored), 1);
    assert!(!samrr.is_unlocked_in_steam(0));
}

#[gpui_kit::test]
fn a_reset_asks_first(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    samrr.choose("Reset…");
    samrr.click_label("Reset statistics");
    samrr.wait_for_game(KEEP);
    assert!(samrr.is_unlocked_in_steam(1));

    samrr.choose("Reset…");
    samrr.click("reset-achievements");
    samrr.click_label("Reset and lock all");
    samrr.wait_for_game(KEEP);
    assert!(!samrr.is_unlocked_in_steam(1));
}

#[gpui_kit::test]
fn a_reset_that_steam_refuses_keeps_the_changes(cx: &mut TestAppContext) {
    let steam = FakeSteam::with_options(&apps(), &["refuse-store"]);
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);

    samrr.choose("Reset…");
    samrr.click_label("Reset statistics");
    samrr.wait_for_game(KEEP);

    assert!(samrr.game(|game| game.error().is_some()));
    assert_eq!(samrr.game(unstored), 1);
}

#[gpui_kit::test]
fn a_game_goes_on_with_a_steam_that_was_started_again(cx: &mut TestAppContext) {
    let steam = FakeSteam::new(&apps());
    let root = steam.install().root().to_owned();
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);

    // The one the agent talks to is gone, and it is told so.
    tell_client(&root, |said| format!("start\tanother\n{said}"));
    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);
    assert_eq!(
        samrr.game(|game| game.error().map(|error| error.kind)),
        Some(AgentErrorKind::NotRunning),
    );
    assert_eq!(samrr.game(unstored), 1);

    // The next time there is a new agent, and nothing was lost.
    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);
    assert!(samrr.is_unlocked_in_steam(0));
}

#[gpui_kit::test]
fn changes_for_one_account_are_not_stored_for_another(cx: &mut TestAppContext) {
    let steam = FakeSteam::new(&apps());
    let root = steam.install().root().to_owned();
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);
    let kind = |samrr: &mut Samrr| samrr.game(|game| game.error().map(|error| error.kind));

    // Steam is started again, and somebody else signs in.
    tell_client(&root, |said| {
        format!("start\tanother\noption\tother-account\n{said}")
    });
    let before = fs::read_to_string(root.join("state.txt")).unwrap();
    for expected in [AgentErrorKind::NotRunning, AgentErrorKind::OtherAccount] {
        samrr.press("ctrl-s");
        samrr.wait_for_game(KEEP);
        assert_eq!(kind(&mut samrr), Some(expected));
        assert_eq!(samrr.game(unstored), 1);
    }
    assert_eq!(fs::read_to_string(root.join("state.txt")).unwrap(), before);

    // Once it is read where this one stands, it can be changed as well.
    samrr.press("ctrl-r");
    samrr.click_label("Discard and reload");
    samrr.wait_for_game(KEEP);
    assert_eq!(kind(&mut samrr), None);
    samrr.unlock(&[0]);
    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);
    assert!(samrr.is_unlocked_in_steam(0));
}

#[gpui_kit::test]
fn what_was_stored_for_one_account_is_not_undone_for_another(cx: &mut TestAppContext) {
    let steam = FakeSteam::with_options(&apps(), &["leave-after-store"]);
    let root = steam.install().root().to_owned();
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);
    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);

    behave(&root);
    misbehave(&root, "other-account");
    samrr.click("try-game-again");
    samrr.wait_for_game(KEEP);

    assert!(samrr.is_unlocked_in_steam(0));
    assert!(!samrr.is_there("undo-stored"));
}

#[gpui_kit::test]
fn what_was_stored_can_be_undone_also_when_it_was_not_read_back(cx: &mut TestAppContext) {
    let steam = FakeSteam::with_options(&apps(), &["leave-after-store"]);
    let root = steam.install().root().to_owned();
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);

    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);
    assert_eq!(
        samrr.game(|game| game.error().map(|error| error.kind)),
        Some(AgentErrorKind::Unread),
    );
    assert_eq!(samrr.game(unstored), 0);
    assert!(samrr.is_there("game-failure"));

    behave(&root);
    samrr.click("try-game-again");
    samrr.wait_for_game(KEEP);
    assert!(samrr.is_unlocked_in_steam(0));

    samrr.click("undo-stored");
    samrr.wait_for_game(KEEP);
    assert!(!samrr.is_unlocked_in_steam(0));
}

#[gpui_kit::test]
fn what_steam_refuses_is_said_and_kept(cx: &mut TestAppContext) {
    let steam = FakeSteam::with_options(&apps(), &["refuse-store"]);
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.open_game(KEEP);

    samrr.unlock(&[0]);
    samrr.click("store");
    samrr.wait_for_game(KEEP);

    assert_eq!(
        samrr.game(|game| game.error().map(|error| error.kind)),
        Some(AgentErrorKind::Refused),
    );
    assert_eq!(samrr.game(unstored), 1);
}

#[gpui_kit::test]
fn what_steam_takes_back_is_not_said_to_be_stored(cx: &mut TestAppContext) {
    let steam = FakeSteam::with_options(&apps(), &["reject-store"]);
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.open_game(KEEP);
    let before = samrr.game(|game| game.editor().unwrap().game().stats[0].value);
    samrr.unlock(&[0]);
    samrr.click_label("Statistics");
    samrr.write_stat(0, "40");
    assert_eq!(samrr.game(unstored), 2);

    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);

    assert!(samrr.is_unlocked_in_steam(0));
    let after = samrr.game(|game| game.editor().unwrap().game().stats[0].value);
    assert_eq!(after, before);
    assert_eq!(samrr.game(unstored), 0);

    // The one that was stored can be undone.
    samrr.click("undo-stored");
    samrr.wait_for_game(KEEP);
    assert!(!samrr.is_unlocked_in_steam(0));
}

#[gpui_kit::test]
fn an_undo_that_steam_takes_back_can_be_tried_again(cx: &mut TestAppContext) {
    let steam = FakeSteam::new(&apps());
    let root = steam.install().root().to_owned();
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.open_game(KEEP);
    let value = |samrr: &mut Samrr| samrr.game(|game| game.editor().unwrap().game().stats[0].value);
    let before = value(&mut samrr);
    samrr.click_label("Statistics");
    samrr.write_stat(0, "40");
    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);

    // Steam is started again, which the first try finds out, and takes the value back.
    tell_client(&root, |said| {
        format!("start\tanother\noption\treject-store\n{said}")
    });
    for _ in 0..2 {
        samrr.click("undo-stored");
        samrr.wait_for_game(KEEP);
        assert_eq!(value(&mut samrr), StatValue::Integer(40));
    }

    let taken_back = "Steam took back 1 change, which the game does not allow.";
    assert_eq!(samrr.text("stored-text"), taken_back);

    // And once more, when it does take it.
    tell_client(&root, |said| {
        said.replace("start\tanother\n", "start\tthird\n")
            .replace("option\treject-store\n", "")
    });
    for _ in 0..2 {
        samrr.click("undo-stored");
        samrr.wait_for_game(KEEP);
    }
    assert_eq!(value(&mut samrr), before);
    assert!(!samrr.is_there("undo-stored"));
}

#[gpui_kit::test]
fn waits_for_steam_to_be_started(cx: &mut TestAppContext) {
    let steam = FakeSteam::with_options(&apps(), &["no-user"]);
    let root = steam.install().root().to_path_buf();
    let mut samrr = Samrr::open_on(cx, steam, computer());

    assert!(samrr.is_there("try-again"));

    FakeSteam::install_in(&root, &apps(), &[]).unwrap();
    samrr.click("try-again");
    samrr.wait_until(|main, cx| !main.library().read(cx).shown().is_empty());

    assert!(!samrr.is_there("try-again"));
}

#[gpui_kit::test]
fn remembers_which_kinds_are_shown(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);

    samrr.click("kind.demo");

    assert_eq!(
        samrr.shown(),
        ["Lantern Keep", "Lantern Keep Demo", "Tidebreaker"]
    );

    let kept = samrr.read("app/samrr-data/settings.json");
    assert!(kept.contains("demo"), "{kept}");
}

#[gpui_kit::test]
fn starts_with_the_settings_there_are(cx: &mut TestAppContext) {
    let computer = computer();
    let folder = computer.path().join("app/samrr-data");
    std::fs::write(
        folder.join("settings.json"),
        r#"{ "kinds": ["demo"], "understood": true }"#,
    )
    .unwrap();

    let mut samrr = Samrr::open_on(cx, FakeSteam::new(&apps()), computer);

    assert_eq!(samrr.shown(), ["Lantern Keep Demo"]);
}

#[gpui_kit::test]
fn draws_only_the_rows_in_sight_of_a_library_of_thousands(cx: &mut TestAppContext) {
    let many: Vec<_> = (1..=2_000)
        .map(|id| {
            FakeApp::game(id, &format!("Game {id:04}"))
                .with_achievement(FakeAchievement::new("ONE", "One", ""))
        })
        .collect();
    let mut samrr = Samrr::open_on(cx, FakeSteam::new(&many), computer());

    assert_eq!(samrr.shown().len(), 2_000);
    assert!(samrr.is_there(("app", 1_u32)));
    assert!(!samrr.is_there(("app", 1_900_u32)));

    // The rows follow the arrow keys: to the first, and then 29 rows of five further down.
    for _ in 0..30 {
        samrr.press("down");
    }
    assert!(!samrr.is_there(("app", 1_u32)));
    assert!(is_marked(&mut samrr, 146));
}

#[gpui_kit::test]
fn keeps_everything_beside_itself_until_told_otherwise(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.click("kind.demo");

    assert!(samrr.exists("app/samrr-data/settings.json"));
    assert!(!samrr.exists("home"));

    samrr.click("settings");
    samrr.click("place-profile");
    samrr.wait_until_moved();

    assert!(samrr.read("home/config/settings.json").contains("demo"));
    assert!(!samrr.exists("app/samrr-data"));

    samrr.click("place-program");
    samrr.wait_until_moved();

    assert!(samrr.read("app/samrr-data/settings.json").contains("demo"));
    assert!(!samrr.exists("app/samrr-location.json"));
    assert!(!samrr.exists("home/config"));
}

#[gpui_kit::test]
fn keeps_everything_in_a_folder_that_is_chosen(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    let chosen = samrr.computer.path().join("stuff");
    std::fs::create_dir(&chosen).unwrap();

    samrr.press("ctrl-,");
    samrr.click("place-folder");
    samrr.answer_folder(None);
    assert!(samrr.exists("app/samrr-data"));

    samrr.click("place-folder");
    samrr.answer_folder(Some(chosen));
    samrr.wait_until_moved();

    assert!(!samrr.exists("app/samrr-data"));
    assert!(samrr.exists("stuff/samrr-data/settings.json"));

    // What is changed from here on goes there too.
    samrr.click_label("Dark");
    assert!(
        samrr
            .read("stuff/samrr-data/settings.json")
            .contains("dark")
    );
    // It is chosen already, and has a button of its own for another one.
    samrr.click("place-folder");
    assert!(!samrr.cx.did_prompt_for_paths());
}

#[gpui_kit::test]
fn a_folder_that_cannot_be_used_leaves_everything_where_it_is(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    let gone = samrr.computer.path().join("gone");

    samrr.click("settings");
    samrr.click("place-folder");
    samrr.answer_folder(Some(gone));
    samrr.wait_until_moved();

    let problem = samrr.text("files-problem");
    assert!(problem.starts_with("Nothing was moved. "), "{problem}");
    samrr.click_label("Dark");
    assert!(samrr.read("app/samrr-data/settings.json").contains("dark"));
}

#[gpui_kit::test]
fn does_without_a_folder_whose_disk_is_not_there(cx: &mut TestAppContext) {
    let computer = computer();
    std::fs::write(
        computer.path().join("app/samrr-location.json"),
        r#"{ "folder": "/no/disk" }"#,
    )
    .unwrap();
    let profile = computer.path().join("home/config");
    fs::create_dir_all(&profile).unwrap();
    fs::write(profile.join("settings.json"), r#"{ "understood": true }"#).unwrap();

    let mut samrr = Samrr::open_on(cx, FakeSteam::new(&apps()), computer);

    assert_eq!(samrr.shown(), ["Lantern Keep", "Tidebreaker"]);
    assert_eq!(samrr.notifications(), 1);
    samrr.click("settings");
    assert!(samrr.is_there("files-problem"));
    assert!(samrr.read("app/samrr-location.json").contains("/no/disk"));
}

#[gpui_kit::test]
fn the_title_bar_does_not_take_the_clicks_of_what_is_in_it(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    assert!(samrr.is_reached_through("title-bar"));

    for button in BAR {
        assert!(!samrr.is_reached_through(button), "{button}");
    }
}

#[gpui_kit::test]
fn a_long_name_never_pushes_the_buttons_out_of_the_window(cx: &mut TestAppContext) {
    let name = "Lantern Keep: The Extremely Long Winter Anniversary Collection";
    let game = FakeApp::game(KEEP, name).with_achievement(FakeAchievement::new(
        "LAMP",
        "First light",
        "Light a lamp",
    ));
    let mut samrr = Samrr::open_on(cx, FakeSteam::new(&[game]), computer());
    samrr.open_game(KEEP);

    // The smallest the window gets, less the three buttons that Windows has at its right. Those of
    // a Mac are at the left, where the bar leaves room for them by itself.
    let width = if cfg!(target_os = "macos") {
        900.
    } else {
        900. - 138.
    };
    samrr.resize(width, 540.);

    let mut taken = 0.;
    for button in BAR {
        let (left, right) = samrr.sides(button);

        assert!(left >= taken, "{button} starts at {left}, before {taken}");
        assert!(right <= width, "{button} ends at {right}");
        taken = right;
    }
}

#[gpui_kit::test]
fn shows_where_everything_will_be_while_steam_is_asked(cx: &mut TestAppContext) {
    let steam = FakeSteam::new(&apps());
    let root = steam.install().root().to_owned();
    let mut samrr = Samrr::open_on(cx, steam, computer());
    assert!(!samrr.is_there("library-loading"));

    hold(&root);
    samrr.click(("app", KEEP));
    assert!(samrr.is_there("game-loading"));
    assert!(!samrr.is_there("unlocked-count"));
    assert!(samrr.is_there("unlocked-count-loading"));

    // What does not depend on the game is there already, and works.
    samrr.click_label("Statistics");
    assert!(samrr.is_there("stats-loading"));
    samrr.click_label("Achievements");
    assert!(samrr.is_there("changes"));
    let_go(&root);

    samrr.wait_for_game(KEEP);
    assert!(!samrr.is_there("game-loading"));
}

#[gpui_kit::test]
fn the_window_is_as_light_or_dark_as_the_card_that_is_chosen(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.click("settings");

    for (card, dark) in [("appearance-dark", true), ("appearance-light", false)] {
        samrr.click(card);

        assert_eq!(samrr.act(|_, cx| cx.theme().is_dark()), dark, "{card}");

        // The colors are those of Samrr, and only this card is chosen.
        let name = if dark { "Samrr Dark" } else { "Samrr Light" };
        assert_eq!(samrr.act(|_, cx| cx.theme().theme_name().clone()), name);
        for other in ["appearance-system", "appearance-dark", "appearance-light"] {
            assert_eq!(samrr.find(other).checked(), Some(other == card), "{other}");
        }
    }

    // Either half of the window on the first card is one of the other two.
    let half = samrr.find("dark-half").bounds();
    let whole = samrr.find("dark-whole").bounds();
    assert_eq!(half.size.width, whole.size.width / 2.);
    assert_eq!(whole.right(), half.right());
}

#[gpui_kit::test]
fn says_which_samrr_it_is_and_who_made_it(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.click("settings");
    assert!(samrr.is_there("version"));

    for (link, address) in [
        ("author", "https://ouss.es"),
        ("disclaimer", "https://samrr.ouss.es/disclaimer.html"),
        ("tip", "https://to.ouss.es/tip"),
        ("sponsor", "https://to.ouss.es/sponsor"),
    ] {
        samrr.click(link);
        assert_eq!(samrr.opened().as_deref(), Some(address));
    }
}

/// How many changes of a game are not stored.
fn unstored(game: &samrr_desktop::GameView) -> usize {
    game.change_count()
}

/// A game with everything that is seldom seen: two achievements to lose, one of them with no
/// date, and statistics with one limit, none, or that only grow.
fn seldom() -> FakeApp {
    FakeApp::game(KEEP, "Lantern Keep")
        .with_achievement(FakeAchievement::new("ONE", "One", "").unlocked(12_345))
        .with_achievement(FakeAchievement::new("TWO", "Two", "").unlocked(0))
        .with_achievement(FakeAchievement::new("THREE", "Three", ""))
        .with_stat(FakeStat::new(
            "Free",
            "Anything goes",
            FakeStatValue::Float(1.5),
        ))
        .with_stat(FakeStat::new("Grows", "Grows", FakeStatValue::Integer(3)).increment_only())
        .with_stat(FakeStat {
            max: None,
            ..FakeStat::new("Least", "Least", FakeStatValue::Integer(3)).between(1, 0)
        })
        .with_stat(FakeStat {
            min: None,
            ..FakeStat::new("Most", "Most", FakeStatValue::Integer(3)).between(0, 9)
        })
}

/// Change what the client of a Steam is told, for whoever asks it next.
fn tell_client(root: &Path, change: impl FnOnce(&str) -> String) {
    let state = root.join("state.txt");
    let said = fs::read_to_string(&state).unwrap();

    fs::write(state, change(&said)).unwrap();
}

/// Tell the client of a Steam to misbehave from here on.
fn misbehave(root: &Path, option: &str) {
    tell_client(root, |said| format!("option\t{option}\n{said}"));
}

/// Have a Steam keep every answer to itself, until it is let go of.
fn hold(root: &Path) {
    fs::write(root.join("state.txt.hold"), "").unwrap();
}

/// Let a Steam answer again.
fn let_go(root: &Path) {
    fs::remove_file(root.join("state.txt.hold")).unwrap();
}

/// Tell the client of a Steam to behave again.
fn behave(root: &Path) {
    tell_client(root, |said| {
        said.split_inclusive('\n')
            .filter(|line| !line.starts_with("option\t"))
            .collect()
    });
}

#[gpui_kit::test]
fn reloading_with_changes_asks_first(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    // With nothing to lose nothing is asked.
    samrr.press("ctrl-r");
    samrr.wait_for_game(KEEP);

    samrr.unlock(&[0, 2]);
    samrr.press("ctrl-r");
    samrr.click_label("Cancel");
    assert_eq!(samrr.game(unstored), 2);

    samrr.click("reload-game");
    samrr.click_label("Discard and reload");
    samrr.wait_for_game(KEEP);
    assert_eq!(samrr.game(unstored), 0);
}

#[gpui_kit::test]
fn storing_nothing_does_nothing(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    samrr.press("ctrl-s");

    assert!(!samrr.game(GameView::is_busy));
    assert!(!samrr.is_there("stored"));
}

#[gpui_kit::test]
fn every_date_that_is_lost_is_counted(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open_on(cx, FakeSteam::new(&[seldom()]), computer());
    samrr.open_game(KEEP);

    samrr.click("select-shown");
    samrr.click("lock");
    samrr.click("store");
    assert!(samrr.says("Locking 2 achievements erases the dates they were unlocked."));
    samrr.click_label("Store and lose 2 dates");
    samrr.wait_for_game(KEEP);

    assert!(!samrr.is_unlocked_in_steam(0));
    assert!(!samrr.is_unlocked_in_steam(1));

    // The box selects all that is shown, and then lets go of all.
    samrr.click("select-shown");
    samrr.click("select-shown");
    samrr.click("unlock");
    assert_eq!(samrr.game(unstored), 0);
}

#[gpui_kit::test]
fn says_what_has_no_way_back(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open_on(cx, FakeSteam::new(&[seldom()]), computer());
    samrr.open_game(KEEP);
    samrr.click_label("Statistics");

    samrr.write_stat(1, "7");
    samrr.click("store");
    samrr.wait_for_game(KEEP);

    // It only grows, so there is nothing to offer.
    assert!(samrr.is_there("stored"));
    assert!(!samrr.is_there("undo-stored"));
}

#[gpui_kit::test]
fn a_statistic_is_taken_back_where_it_is_listed(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.click_label("Statistics");
    samrr.write_stat(0, "40");
    assert_eq!(samrr.game(unstored), 1);

    samrr.click(("drop-stat", 0_usize));

    assert_eq!(samrr.game(unstored), 0);
    assert!(!samrr.is_there(("drop-stat", 0_usize)));
}

#[gpui_kit::test]
fn what_does_not_fit_does_not_hold_up_what_does(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);
    samrr.click_label("Statistics");
    samrr.write_stat(0, "4000");

    let warning = samrr.text(("store-warning", 0_usize));
    assert_eq!(warning, "1 statistic does not fit and will be left out");
    samrr.click("store");
    samrr.wait_for_game(KEEP);

    assert!(samrr.is_unlocked_in_steam(0));
    assert!(!samrr.is_there(("store-warning", 0_usize)));
}

#[gpui_kit::test]
fn a_game_with_one_side_says_so_on_the_other(cx: &mut TestAppContext) {
    let only_stats = FakeApp::game(KEEP, "Lantern Keep").with_stat(FakeStat::new(
        "Lamps",
        "Lamps",
        FakeStatValue::Integer(1),
    ));
    let only_achievements = FakeApp::game(TIDE, "Tidebreaker")
        .with_achievement(FakeAchievement::new("SAIL", "Set sail", ""));
    let steam = FakeSteam::new(&[only_stats, only_achievements]);
    let mut samrr = Samrr::open_on(cx, steam, computer());

    // The side that has something is the one that is shown.
    samrr.open_game(KEEP);
    assert!(samrr.is_there(("stat-value", 0_usize)));
    samrr.click_label("Achievements");
    assert!(!samrr.is_there(("achievement", 0_usize)));
    assert!(samrr.is_there("no-achievements"));
    assert!(!samrr.is_there("unlocked-count"));
    assert!(!samrr.is_there("unlocked-count-loading"));

    samrr.switch_to(TIDE);
    samrr.wait_for_game(TIDE);
    assert!(samrr.is_there(("achievement", 0_usize)));
    samrr.click_label("Statistics");
    assert!(!samrr.is_there(("stat-value", 0_usize)));
    assert!(samrr.is_there("no-stats"));
}

#[gpui_kit::test]
fn achievements_are_put_in_another_order(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open_on(cx, FakeSteam::new(&[seldom()]), computer());
    samrr.open_game(KEEP);
    let top = |samrr: &mut Samrr, place: usize| {
        samrr.act(|window, _| f32::from(window.find(("achievement", place)).bounds().top()))
    };
    assert!(top(&mut samrr, 2) > top(&mut samrr, 1));

    samrr.click("order");
    samrr.click_label("By name");

    // One, Three, Two.
    assert!(top(&mut samrr, 2) < top(&mut samrr, 1));

    // A narrow window leaves out words and no row.
    let width = |samrr: &mut Samrr| {
        let (left, right) = samrr.sides("search-achievements");

        right - left
    };
    let wide = width(&mut samrr);
    samrr.resize(900., 540.);
    assert!(width(&mut samrr) < wide);
    assert!(samrr.is_there(("achievement", 1_usize)));
}

#[gpui_kit::test]
fn shows_the_game_in_steam(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    samrr.click("show-in-steam");

    assert_eq!(
        samrr.opened().as_deref(),
        Some("steam://nav/games/details/10")
    );
}

#[gpui_kit::test]
fn a_game_steam_does_not_give_can_be_asked_for_again(cx: &mut TestAppContext) {
    let steam = FakeSteam::new(&apps());
    let root = steam.install().root().to_owned();
    let mut samrr = Samrr::open_on(cx, steam, computer());

    for option in ["no-pipe", "old-client"] {
        misbehave(&root, option);
        samrr.click(("app", KEEP));
        samrr.wait_for_game(KEEP);
        assert!(samrr.is_there("game-failure"), "{option}");
        let is_closed = option == "no-pipe";
        assert_eq!(samrr.says("Start Steam, sign in"), is_closed, "{option}");

        behave(&root);
        samrr.click("try-game-again");
        samrr.wait_for_game(KEEP);
        assert!(!samrr.is_there("game-failure"), "{option}");

        samrr.click("back");
    }
}

#[gpui_kit::test]
fn an_error_with_nothing_to_lose_can_be_dismissed(cx: &mut TestAppContext) {
    let steam = FakeSteam::new(&apps());
    let schema = steam.install().schema(KEEP);
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.open_game(KEEP);

    fs::write(schema, "damaged").unwrap();
    samrr.press("ctrl-r");
    samrr.wait_for_game(KEEP);

    // What was there stays, with what went wrong beside it.
    assert!(samrr.is_there(("achievement", 0_usize)));
    assert!(samrr.is_there(("store-warning", 0_usize)));

    samrr.click_label("Dismiss");
    assert!(!samrr.is_there(("store-warning", 0_usize)));
}

#[gpui_kit::test]
fn nothing_changes_while_steam_is_asked(cx: &mut TestAppContext) {
    let steam = FakeSteam::new(&apps());
    let root = steam.install().root().to_owned();
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);
    samrr.select(&[2]);
    hold(&root);
    samrr.click("store");
    assert!(samrr.game(GameView::is_busy));

    // Neither a row nor a key does anything until Steam answered.
    samrr.click(("achievement", 3_usize));
    samrr.click(("achievement", 2_usize));
    samrr.press("ctrl-s");
    samrr.press("ctrl-r");
    assert_eq!(samrr.game(unstored), 1);
    assert!(!samrr.is_there("ok"));
    let_go(&root);

    samrr.wait_for_game(KEEP);
    assert!(samrr.is_unlocked_in_steam(0));
    assert!(!samrr.is_unlocked_in_steam(2));
}

#[gpui_kit::test]
fn opening_the_game_that_is_open_changes_nothing(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);

    // There is nowhere to go back to before one is, and nothing to store or to search.
    for key in [BACK, "ctrl-s", "ctrl-f"] {
        samrr.press(key);
    }
    assert!(!samrr.is_a_game_open());

    samrr.open_game(KEEP);
    samrr.unlock(&[0]);
    samrr.switch_to(KEEP);

    assert_eq!(samrr.game(unstored), 1);
    assert!(!samrr.is_there("search-library"));
}

#[gpui_kit::test]
fn the_mouse_goes_back_too(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    samrr.act(|window, cx| {
        let middle = point(px(400.), px(400.));
        let back = MouseButton::Navigate(NavigationDirection::Back);

        window.pointer_move(middle, None, cx);
        window.pointer_down(middle, back, cx);
        window.pointer_up(middle, back, cx);
    });

    assert!(!samrr.is_a_game_open());
}

#[gpui_kit::test]
fn the_system_closes_the_window_only_with_nothing_to_lose(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    assert!(samrr.may_be_closed());

    samrr.open_game(KEEP);
    samrr.unlock(&[0]);
    assert!(!samrr.may_be_closed());
    assert!(samrr.is_there("ok"));

    // Asking again does not ask twice.
    assert!(!samrr.may_be_closed());
    samrr.click_label("Keep editing");
    samrr.let_time_pass();
    assert!(!samrr.is_there("ok"));
}

#[gpui_kit::test]
fn a_library_steam_does_not_give_can_be_asked_for_again(cx: &mut TestAppContext) {
    let steam = FakeSteam::with_options(&apps(), &["no-pipe"]);
    let root = steam.install().root().to_owned();
    let mut samrr = Samrr::open_on(cx, steam, computer());
    assert!(samrr.is_there("failure"));

    let failure = samrr.find("failure");
    assert!(failure.label().unwrap().contains("Start it, sign in"));
    samrr.click("open-steam");
    assert_eq!(samrr.opened().as_deref(), Some("steam://open/main"));

    // Another reason is told in its own words, and does not send anyone to Steam.
    behave(&root);
    misbehave(&root, "old-client");
    samrr.click("try-again");
    samrr.wait_until(|main, cx| !main.library().read(cx).is_loading());
    assert!(samrr.is_there("failure"));
    assert!(!samrr.is_there("open-steam"));

    behave(&root);
    samrr.press("ctrl-r");
    samrr.wait_until(|main, cx| !main.library().read(cx).shown().is_empty());
    assert!(!samrr.is_there("failure"));
}

#[gpui_kit::test]
fn a_library_that_is_not_read_again_stays_and_says_so(cx: &mut TestAppContext) {
    let steam = FakeSteam::new(&apps());
    let root = steam.install().root().to_owned();
    let mut samrr = Samrr::open_on(cx, steam, computer());
    let read =
        |main: &samrr_desktop::MainView, cx: &gpui_kit::App| !main.library().read(cx).is_loading();
    assert!(!samrr.is_there("library-warning"));

    misbehave(&root, "no-pipe");
    samrr.click("reload-library");
    samrr.wait_until(read);
    assert!(samrr.is_there("library-warning"));
    assert_eq!(samrr.shown(), ["Lantern Keep", "Tidebreaker"]);
    assert!(!samrr.is_there("failure"));

    behave(&root);
    samrr.click("reload-library");
    samrr.wait_until(read);
    assert!(!samrr.is_there("library-warning"));
}

#[gpui_kit::test]
fn the_menu_says_when_there_is_no_library_either(cx: &mut TestAppContext) {
    // The account has a game that no file of Steam knows about, and nothing else.
    let steam = FakeSteam::new(&[]);
    let root = steam.install().root().to_owned();
    tell_client(&root, |said| format!("{said}app\t{UNLISTED}\n"));
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.write("40");
    samrr.press("enter");
    samrr.wait_for_game(UNLISTED);

    samrr.click("switch-game");
    assert!(!samrr.is_there("library-failure"));
    misbehave(&root, "no-pipe");
    samrr.click("reload-library");
    samrr.wait_until(|main, cx| !main.library().read(cx).is_loading());

    assert!(samrr.is_there("library-failure"));
}

#[gpui_kit::test]
fn the_library_is_read_once_however_often_it_is_asked_for(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    let before = samrr.started();

    samrr.hold("ctrl-r");
    samrr.wait_until(|main, cx| !main.library().read(cx).is_loading());

    assert_eq!(samrr.started(), before + 1);
}

#[gpui_kit::test]
fn says_when_the_library_may_be_short(cx: &mut TestAppContext) {
    let steam = FakeSteam::new(&apps());
    fs::remove_dir_all(steam.install().app_info_parts()).unwrap();
    let picture = steam.install().library_cache().join("10/header.jpg");
    fs::create_dir_all(picture.parent().unwrap()).unwrap();
    image::RgbImage::new(46, 21).save(picture).unwrap();

    let mut samrr = Samrr::open_on(cx, steam, computer());

    assert_eq!(samrr.shown(), ["Lantern Keep"]);
    assert!(samrr.hover("library-warning"));
}

#[gpui_kit::test]
fn says_why_no_app_is_shown(cx: &mut TestAppContext) {
    let steam = FakeSteam::new(&[
        FakeApp::game(1, "Tidebreaker").with_achievement(FakeAchievement::new("A", "A", "")),
        FakeApp::game(2, "Harbor One"),
        FakeApp::game(3, "Harbor Two"),
        FakeApp::game(4, "Dock 77"),
    ]);
    let mut samrr = Samrr::open_on(cx, steam, computer());

    // A number is asked about, also when it is in the name of one that is left out.
    samrr.write("77");
    assert!(samrr.is_there("look-for"));
    assert!(!samrr.is_there("show-unmanageable"));

    samrr.press("ctrl-a");
    samrr.write("harbor");
    assert!(samrr.says("2 apps are left out, with no achievements and no statistics."));
    samrr.click_label("Show them");
    assert_eq!(samrr.shown(), ["Harbor One", "Harbor Two"]);
    samrr.press("escape");

    // Of a kind the account has nothing of, and then of no kind at all.
    samrr.click("kind.mod");
    samrr.click("kind.game");
    assert_eq!(samrr.shown(), [] as [&str; 0]);
    assert!(samrr.says("The account has no apps of the kinds that are shown."));
    samrr.click("kind.mod");
    assert!(samrr.says("Choose at least one kind of app to show."));
    samrr.press("down");
    samrr.press("enter");
    assert!(!samrr.is_a_game_open());
}

#[gpui_kit::test]
fn an_app_is_asked_for_once_however_often_enter_is_pressed(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.write(&UNLISTED.to_string());

    samrr.act(|window, cx| {
        window.press("enter", cx);
        window.press("enter", cx);
    });

    samrr.wait_until(|main, cx| {
        main.game().is_some() || main.library().read(cx).not_found().is_some()
    });
}

#[gpui_kit::test]
fn the_menu_shows_where_its_rows_will_be(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.press("ctrl-k");
    samrr.write("nothing has this name");
    assert!(!samrr.is_there("library-loading"));

    assert!(samrr.click_and_look("reload-library", |window| {
        window.try_find("library-loading").is_some()
    }));

    samrr.wait_until(|main, cx| !main.library().read(cx).is_loading());
    assert!(!samrr.is_there("library-loading"));
}

#[gpui_kit::test]
fn the_page_shows_where_its_games_will_be(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.write("nothing has this name");

    assert!(samrr.click_and_look("reload-library", |window| {
        window.try_find("library-loading").is_some()
    }));

    samrr.wait_until(|main, cx| !main.library().read(cx).is_loading());
    assert!(!samrr.is_there("library-loading"));
}

#[gpui_kit::test]
fn the_games_are_where_the_page_showed_them(cx: &mut TestAppContext) {
    let games: Vec<_> = (1..=12)
        .map(|id| {
            FakeApp::game(id, &format!("Game {id:02}"))
                .with_achievement(FakeAchievement::new("ONE", "One", ""))
        })
        .collect();
    let mut samrr = Samrr::open_on(cx, FakeSteam::new(&games), computer());
    let places: Vec<_> = (1..=12)
        .map(|id: u32| samrr.find(("app", id)).bounds())
        .collect();

    // Five beside each other, as far from the left as everything else on the page.
    for (place, bounds) in places.iter().enumerate() {
        assert_eq!(bounds.left(), places[place % 5].left());
        assert_eq!(bounds.top(), places[place / 5 * 5].top());
    }
    assert_eq!(places[0].left(), px(12.));
    assert!(places[1].left() >= places[0].right());
    assert!(places[5].top() >= places[0].bottom());

    // The pointer is seen on a game that is not marked.
    let before = samrr.colors(("app", 2_u32));
    samrr.act(|window, cx| window.hover(("app", 2_u32), cx));
    assert_ne!(samrr.colors(("app", 2_u32)), before);

    // Exactly as many as five rows are high, so there are no more.
    let row = f32::from(places[5].top() - places[0].top());
    samrr.write("nothing has this name");
    samrr.resize(1180., 5. * row);
    let coming = samrr.click_and_look("reload-library", |window| {
        let coming = (0..30_usize).map(|place| window.try_find(("app-loading", place)));

        coming.flatten().map(|it| it.bounds()).collect::<Vec<_>>()
    });
    assert_eq!(coming.len(), 25);
    assert_eq!(coming[..12], places);
}

#[gpui_kit::test]
fn the_arrow_keys_go_every_way(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);

    // Until one is marked, left and right go through what is written.
    samrr.write("kepl");
    samrr.press("left");
    samrr.press("left");
    samrr.write("e");
    samrr.press("right");
    samrr.press("delete");
    assert_eq!(samrr.shown(), ["Lantern Keep"]);
    samrr.press("escape");

    // To the first, the second, and back again. Up from the first row is nowhere.
    for key in ["down", "right", "left", "up"] {
        samrr.press(key);
    }
    samrr.press("enter");

    samrr.wait_for_game(KEEP);
}

#[gpui_kit::test]
fn games_of_the_same_name_are_told_apart(cx: &mut TestAppContext) {
    let game = |id, name: &str, systems| {
        FakeApp::game(id, name)
            .for_systems(systems)
            .with_achievement(FakeAchievement::new("A", "A", ""))
    };
    let steam = FakeSteam::new(&[
        game(1, "Harbor", "windows"),
        game(2, "Harbor", "macos"),
        game(3, "Harbor", "linux"),
        game(4, "Tide", "windows"),
        game(5, "Tide", "windows"),
        game(6, "Editor", "windows").of_kind("Tool"),
        game(7, "Editor", "windows").of_kind("Mod"),
    ]);
    let mut samrr = Samrr::open_on(cx, steam, computer());

    assert!(samrr.hover(("app", 1_u32)));
    samrr.click("kind.software");
    samrr.click("kind.mod");
    assert!(samrr.is_there(("app", 6_u32)));

    // In the menu the mark is what explains itself.
    samrr.open_game(1);
    samrr.press("ctrl-k");
    samrr.write("harbor");
    assert!(samrr.hover(("difference", 2_u32)));
}

#[gpui_kit::test]
fn a_statistic_says_what_the_game_calls_it(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open_on(cx, FakeSteam::new(&[seldom()]), computer());
    samrr.open_game(KEEP);
    samrr.click_label("Statistics");

    assert!(samrr.hover(("stat-name", 0_usize)));
    // The game calls this one what the player does.
    assert!(!samrr.hover(("stat-name", 1_usize)));
}

#[gpui_kit::test]
fn the_folder_can_be_changed_again(cx: &mut TestAppContext) {
    let computer = computer();
    let (first, second) = (
        computer.path().join("first"),
        computer.path().join("second"),
    );
    fs::create_dir(&first).unwrap();
    fs::create_dir(&second).unwrap();
    let mut samrr = Samrr::open_on(cx, FakeSteam::new(&apps()), computer);
    samrr.open_game(KEEP);

    samrr.click("settings");
    // What is chosen already is where everything is.
    samrr.click("place-program");
    assert!(samrr.exists("app/samrr-data"));
    samrr.click("place-folder");
    samrr.answer_folder(Some(first));
    samrr.wait_until_moved();
    assert!(samrr.exists("first/samrr-data"));

    samrr.click("change-folder");
    samrr.answer_folder(Some(second));
    samrr.wait_until_moved();
    assert!(samrr.exists("second/samrr-data"));
}

#[gpui_kit::test]
fn a_place_that_can_be_chosen_looks_like_it(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.click("settings");
    samrr.let_time_pass();
    let folder = samrr.computer.path().join("app").join("samrr-data");
    assert_eq!(samrr.text("files-state"), folder.to_str().unwrap());
    assert!(samrr.hover("files-state"));

    // The pointer changes how another place looks, and not the one that is chosen.
    for (place, chosen) in [("place-program", true), ("place-profile", false)] {
        samrr.act(|window, cx| window.hover("version", cx));
        let before = samrr.colors(place);
        assert_eq!(samrr.find(place).checked(), Some(chosen));

        samrr.act(|window, cx| window.hover(place, cx));
        assert_eq!(samrr.colors(place) == before, chosen, "{place}");
    }

    // What can be chosen has its full colors.
    let border = samrr.act(|_, cx| cx.theme().border);
    let colors = samrr.colors("place-profile");
    assert!(colors.iter().any(|(_, color)| *color == border));
}

#[gpui_kit::test]
fn a_statistic_has_one_limit_both_or_none(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open_on(cx, FakeSteam::new(&[seldom()]), computer());
    samrr.open_game(KEEP);
    samrr.click_label("Statistics");
    for (place, note) in ["Any number", "Only grows", "At least 1", "At most 9"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(samrr.text(("stat-note", place)), note);
    }

    // The first of these cannot be less than 1, and the second no more than 9.
    for (place, written, fits) in [(2_usize, "0", false), (2, "99", true), (3, "10", false)] {
        samrr.write_stat(place, written);
        samrr.press("enter");

        assert_eq!(
            !samrr.is_there(("store-warning", 0_usize)),
            fits,
            "{written}"
        );
    }
}

#[gpui_kit::test]
fn achievements_are_selected_from_the_keyboard(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.press("ctrl-f");
    samrr.press("enter");

    // The first is let go of again, and the keys go on from it to the second and the third.
    samrr.select(&[0, 0]);
    for key in ["down", "down", "enter"] {
        samrr.press(key);
    }
    samrr.click("unlock");

    assert_eq!(samrr.game(unstored), 1);
    assert!(samrr.game(|game| game.editor().unwrap().is_unlocked(2)));
}

#[gpui_kit::test]
fn a_game_is_chosen_in_the_menu_by_its_rows(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.press("ctrl-k");

    samrr.press("down");
    samrr.press("down");
    samrr.press("enter");
    samrr.wait_for_game(TIDE);

    // A press that is let go of beside the row opens nothing, nor do the arrow keys after it.
    samrr.press("ctrl-k");
    samrr.act(|window, cx| {
        let row = window.find(("app", KEEP)).bounds().center();

        window.pointer_move(row, None, cx);
        window.pointer_down(row, MouseButton::Left, cx);
        window.pointer_up(point(row.x, px(2.)), MouseButton::Left, cx);
    });
    samrr.press("down");
    assert_eq!(samrr.game(|game| game.app().id), TIDE);

    if !samrr.is_there("search-library") {
        samrr.press("ctrl-k");
    }
    samrr.click(("app", KEEP));
    samrr.wait_for_game(KEEP);
}

/// A server on this computer that lists one release, whose files are all there, as often as it is
/// asked. Gives its address, and counts how often that was.
fn releases(version: &'static str) -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(AtomicUsize::new(0));
    let counter = asked.clone();
    let file = format!("samrr-{version}-{}-{}.zip", consts::ARCH, consts::OS);
    let list = format!(
        r#"[{{"tag_name":"v{version}","draft":false,"prerelease":false,"assets":[{{"name":"{file}"}}]}}]"#
    );

    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let _asked = BufReader::new(stream.try_clone().unwrap())
                .lines()
                .map_while(Result::ok)
                .take_while(|line| !line.is_empty())
                .count();

            counter.fetch_add(1, Ordering::Relaxed);
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{list}",
                list.len(),
            )
            .unwrap();
        }
    });

    (address, asked)
}

#[gpui_kit::test]
fn the_risk_is_told_once_and_nobody_is_asked_anything_before(cx: &mut TestAppContext) {
    let (address, asked) = releases("99.0.0");
    let steam = FakeSteam::new(&apps());
    let mut samrr = Samrr::open_asking(cx, steam, new_computer(), address);
    samrr.let_time_pass();

    assert!(samrr.says("You use Samrr at your own risk."));
    samrr.click("read-disclaimer");
    let read = samrr.opened();
    assert_eq!(
        read.as_deref(),
        Some("https://samrr.ouss.es/disclaimer.html")
    );

    // No key makes it go away but the one that says it is understood.
    samrr.press("escape");
    samrr.let_time_pass();
    assert!(samrr.is_asked());
    assert_eq!(asked.load(Ordering::Relaxed), 0);

    samrr.click("understood");
    samrr.wait_until(|_, cx| Settings::get(cx).newest.is_some());
    assert!(!samrr.is_asked());
    let settings = samrr.read("app/samrr-data/settings.json");
    assert!(settings.contains("\"understood\": true"), "{settings}");
}

#[gpui_kit::test]
fn the_risk_is_understood_from_the_keyboard_too(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open_on(cx, FakeSteam::new(&apps()), new_computer());
    samrr.let_time_pass();
    assert!(!samrr.cx.update(|cx| Settings::get(cx).understood));

    // Enter is for the button that has the focus, which is not the one that agrees.
    samrr.press("enter");
    samrr.let_time_pass();
    assert!(samrr.opened().is_some());
    assert!(samrr.is_asked());

    samrr.press("tab");
    samrr.press("enter");
    samrr.let_time_pass();
    assert!(!samrr.is_asked());
    assert!(samrr.cx.update(|cx| Settings::get(cx).understood));
}

#[gpui_kit::test]
fn tells_of_a_newer_samrr_once_a_day(cx: &mut TestAppContext) {
    let (address, asked) = releases("99.0.0");
    let steam = FakeSteam::new(&apps());
    let mut samrr = Samrr::open_asking(cx, steam, computer(), address);
    samrr.wait_until(|_, cx| Settings::get(cx).newest.is_some());
    samrr.let_time_pass();

    assert_eq!(samrr.notifications(), 1);
    samrr.click("get-newer");
    let download = Some("https://to.ouss.es/samrr/download");
    assert_eq!(samrr.opened().as_deref(), download);

    // It can be found again in the settings, and turned off there.
    samrr.click("settings");
    samrr.click("newer");
    assert_eq!(samrr.opened().as_deref(), download);
    assert_eq!(samrr.find("updates").checked(), Some(true));
    samrr.click("updates");
    assert_eq!(samrr.find("updates").checked(), Some(false));
    assert!(
        samrr
            .read("app/samrr-data/settings.json")
            .contains("\"updates\": false")
    );
    assert_eq!(asked.load(Ordering::Relaxed), 1);
}

#[gpui_kit::test]
fn does_not_ask_again_the_same_day_nor_when_it_must_not(cx: &mut TestAppContext) {
    let today = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();

    for settings in [
        format!(r#"{{ "understood": true, "asked_at": {today} }}"#),
        r#"{ "understood": true, "updates": false }"#.to_owned(),
    ] {
        let (address, asked) = releases("99.0.0");
        let computer = computer();
        fs::write(
            computer.path().join("app/samrr-data/settings.json"),
            settings,
        )
        .unwrap();
        let mut samrr = Samrr::open_asking(cx, FakeSteam::new(&apps()), computer, address);

        samrr.let_time_pass();
        assert_eq!(asked.load(Ordering::Relaxed), 0);
        assert_eq!(samrr.notifications(), 0);
    }
}

#[gpui_kit::test]
fn says_nothing_when_this_is_the_newest_or_nobody_answers(cx: &mut TestAppContext) {
    let (address, asked) = releases("0.0.1");
    let mut samrr = Samrr::open_asking(cx, FakeSteam::new(&apps()), computer(), address);
    samrr.wait_until(|_, cx| Settings::get(cx).asked_at > 0);
    assert_eq!(asked.load(Ordering::Relaxed), 1);
    assert_eq!(samrr.notifications(), 0);
    samrr.click("settings");
    assert!(!samrr.is_there("newer"));

    // Nobody listens there, so it is asked again the next time.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let nowhere = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let mut samrr = Samrr::open_asking(cx, FakeSteam::new(&apps()), computer(), nowhere);
    thread::sleep(Duration::from_millis(300));
    samrr.let_time_pass();
    assert_eq!(samrr.notifications(), 0);
    assert_eq!(samrr.cx.update(|cx| Settings::get(cx).asked_at), 0);
}

#[gpui_kit::test]
fn all_settings_are_in_sight_in_a_window_of_the_size_it_opens_with(cx: &mut TestAppContext) {
    let (address, _asked) = releases("99.0.0");
    let steam = FakeSteam::new(&apps());
    let mut samrr = Samrr::open_asking(cx, steam, computer(), address);
    samrr.wait_until(|_, cx| Settings::get(cx).newest.is_some());
    samrr.click("settings");
    samrr.let_time_pass();

    let last = samrr.find("newer").bounds();
    let settings = samrr.find("surface").bounds();
    assert!(
        last.bottom() < settings.bottom(),
        "{last:?} in {settings:?}"
    );
}

#[gpui_kit::test]
fn a_backup_leads_back_to_where_the_player_stood(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    let file = samrr.computer.path().join("keep.json");
    let before: Vec<_> = (0..3)
        .map(|place| samrr.is_unlocked_in_steam(place))
        .collect();

    // What is not stored yet is not part of it.
    samrr.unlock(&[0]);
    samrr.choose("Back up…");
    samrr.answer_new_file(Some(file.clone()));
    samrr.wait_until(|_, _| file.is_file());
    samrr.let_time_pass();
    assert_eq!(samrr.notifications(), 1);

    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);
    assert!(samrr.is_unlocked_in_steam(0));

    samrr.choose("Restore a backup…");
    samrr.answer_folder(Some(file));
    samrr.wait_until(|main, cx| main.game().unwrap().read(cx).change_count() == 1);
    assert_eq!(samrr.notifications(), 2);

    // It is stored like any other change, and asks about the date it loses.
    samrr.press("ctrl-s");
    samrr.click_label("Store and lose 1 date");
    samrr.wait_for_game(KEEP);
    let after: Vec<_> = (0..3)
        .map(|place| samrr.is_unlocked_in_steam(place))
        .collect();
    assert_eq!(after, before);
}

#[gpui_kit::test]
fn says_what_stands_in_the_way_of_a_backup(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    // Never mind is an answer too.
    samrr.choose("Back up…");
    samrr.answer_new_file(None);
    samrr.choose("Restore a backup…");
    samrr.answer_folder(None);
    assert_eq!(samrr.notifications(), 0);

    let nowhere = samrr.computer.path().join("no/keep.json");
    samrr.choose("Back up…");
    samrr.answer_new_file(Some(nowhere.clone()));
    samrr.wait_for_notifications(1);
    samrr.choose("Restore a backup…");
    samrr.answer_folder(Some(nowhere));
    samrr.wait_for_notifications(2);
    assert_eq!(samrr.game(unstored), 0);
}

#[gpui_kit::test]
fn a_backup_is_not_restored_while_steam_is_asked(cx: &mut TestAppContext) {
    let steam = FakeSteam::new(&apps());
    let root = steam.install().root().to_owned();
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.open_game(KEEP);
    let file = samrr.computer.path().join("keep.json");
    samrr.choose("Back up…");
    samrr.answer_new_file(Some(file.clone()));
    samrr.wait_for_notifications(1);

    samrr.unlock(&[0]);
    samrr.choose("Restore a backup…");
    hold(&root);
    samrr.press("ctrl-s");
    assert!(samrr.game(GameView::is_busy));
    samrr.answer_folder(Some(file));
    samrr.wait_for_notifications(2);
    let_go(&root);
    samrr.wait_for_game(KEEP);

    assert!(samrr.is_unlocked_in_steam(0));
    assert_eq!(samrr.game(unstored), 0);
}

/// What the history says, a text for each time something was changed.
fn history(samrr: &mut Samrr<'_>, entries: usize) -> Vec<String> {
    samrr.let_time_pass();

    (0..entries)
        .map(|place| samrr.text(("history-entry", place)))
        .collect()
}

#[gpui_kit::test]
fn writes_down_what_it_changes_in_steam(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.click("history");
    samrr.let_time_pass();
    assert!(samrr.is_there("no-history"));
    assert!(!samrr.is_there("clear-history"));
    samrr.press("escape");
    samrr.let_time_pass();

    samrr.open_game(KEEP);
    samrr.unlock(&[0]);
    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);
    samrr.click("undo-stored");
    samrr.wait_for_game(KEEP);
    samrr.choose("Reset…");
    samrr.click_label("Reset statistics");
    samrr.wait_for_game(KEEP);
    samrr.click("back");
    samrr.open_game(TIDE);
    samrr.unlock(&[0]);
    samrr.press("ctrl-s");
    samrr.wait_for_game(TIDE);

    samrr.choose("History");
    assert_eq!(history(&mut samrr, 1), ["Tidebreaker: 1 change stored"]);
    assert!(!samrr.is_there("clear-history"));
    samrr.press("escape");
    samrr.let_time_pass();

    samrr.click("back");
    samrr.click("history");
    assert_eq!(
        history(&mut samrr, 4),
        [
            "Tidebreaker: 1 change stored",
            "Lantern Keep: reset",
            "Lantern Keep: 1 change undone",
            "Lantern Keep: 1 change stored",
        ]
    );
    let written = samrr.read("app/samrr-data/history.jsonl");
    assert!(written.contains(r#""locked":{"id":"#), "{written}");
    assert!(written.contains(r#""unlocked_at":"#), "{written}");

    samrr.click("clear-history");
    samrr.click_label("Cancel");
    assert!(samrr.is_there("clear-history"));
    samrr.click("clear-history");
    samrr.click_label("Clear");
    samrr.let_time_pass();
    assert!(samrr.is_there("no-history"));
    assert!(
        !samrr
            .computer
            .path()
            .join("app/samrr-data/history.jsonl")
            .exists()
    );
}

#[gpui_kit::test]
fn a_history_that_does_not_go_says_so(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);
    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);
    samrr.click("back");
    samrr.click("history");
    samrr.let_time_pass();

    // Something else has its place now, which is not removed.
    let place = samrr.computer.path().join("app/samrr-data/history.jsonl");
    fs::remove_file(&place).unwrap();
    fs::create_dir(&place).unwrap();
    samrr.click("clear-history");
    samrr.click_label("Clear");

    samrr.wait_for_notifications(1);
    assert!(place.is_dir());
}

/// Two games that were played and one that never was, on a Steam that knows of it.
fn played() -> FakeSteam {
    let game = |id, name: &str, unlocked: u32| {
        (0..4).fold(FakeApp::game(id, name), |game, it| {
            let achievement = FakeAchievement::new(&format!("A{it}"), "One", "");

            game.with_achievement(if it < unlocked {
                achievement.unlocked(12_345)
            } else {
                achievement
            })
        })
    };

    FakeSteam::new(&[
        game(1, "Amber", 1).played(30, 1_700_000_000),
        game(2, "Bell", 0),
        game(3, "Cobalt", 3).played(600, 1_600_000_000),
    ])
}

#[gpui_kit::test]
fn sorts_the_games_and_keeps_to_it(cx: &mut TestAppContext) {
    let computer = computer();
    let settings = computer.path().join("app/samrr-data/settings.json");
    let mut samrr = Samrr::open_on(cx, played(), computer);
    assert_eq!(samrr.shown(), ["Amber", "Bell", "Cobalt"]);

    for (order, sorted) in [
        ("Last played", ["Amber", "Cobalt", "Bell"]),
        ("Most played", ["Cobalt", "Amber", "Bell"]),
        ("Most complete", ["Cobalt", "Amber", "Bell"]),
        ("By name", ["Amber", "Bell", "Cobalt"]),
    ] {
        samrr.click("library-order");
        samrr.click_label(order);
        assert_eq!(samrr.shown(), sorted, "{order}");
    }

    // What is pinned is first, whatever the order, until it is let go of.
    samrr.act(|window, cx| window.hover(("app", 3_u32), cx));
    samrr.click(("pin", 3_u32));
    assert_eq!(samrr.shown(), ["Cobalt", "Amber", "Bell"]);
    assert!(
        samrr
            .main
            .read_with(samrr.cx, |main, _| main.game().is_none())
    );
    let written = fs::read_to_string(&settings).unwrap();
    assert!(written.contains("\"order\": \"name\""), "{written}");
    assert!(written.contains("\"pinned\": [\n    3\n  ]"), "{written}");
    samrr.click(("pin", 3_u32));
    assert_eq!(samrr.shown(), ["Amber", "Bell", "Cobalt"]);
}

#[gpui_kit::test]
fn the_buttons_of_a_game_are_in_the_corners_of_its_picture(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.act(|window, cx| window.hover(("app", KEEP), cx));
    let [card, pin, info] = ["app", "pin", "info"].map(|id| samrr.find((id, KEEP)).bounds());

    // The picture is 8 from the edge of what is clicked, and they are 6 from that of the picture.
    let corner = gpui_kit::px(14.);
    assert_eq!(
        (pin.top(), info.top()),
        (card.top() + corner, card.top() + corner)
    );
    assert_eq!(pin.right(), card.right() - corner);
    assert_eq!(info.left(), card.left() + corner);
}

#[gpui_kit::test]
fn knows_the_progress_of_a_game_that_was_open(cx: &mut TestAppContext) {
    let steam = played();
    let root = steam.install().root().to_owned();
    let filed = steam
        .install()
        .achievement_progress(samrr_fake_steam::ACCOUNT_ID);
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.click("library-order");
    samrr.click_label("Most complete");
    assert_eq!(samrr.shown(), ["Cobalt", "Amber", "Bell"]);

    // Steam says nothing of this one until it is opened.
    samrr.open_game(2);
    samrr.unlock(&[0, 1, 2, 3]);
    samrr.press("ctrl-s");
    samrr.wait_for_game(2);
    samrr.click("back");
    assert_eq!(samrr.shown(), ["Bell", "Cobalt", "Amber"]);

    // It stays that way when the files of Steam are read again.
    samrr.press("ctrl-r");
    samrr.wait_until(|main, cx| !main.library().read(cx).is_loading());
    assert_eq!(samrr.shown(), ["Bell", "Cobalt", "Amber"]);

    // What they say of it was so before, until Steam asked again.
    let said = fs::read_to_string(&filed).unwrap();
    let said_at = |time: u64| {
        let entry = format!(r#""mapCache":[[2,{{"unlocked":0,"total":4,"cache_time":{time}}}],"#);

        said.replace(r#""mapCache":["#, &entry)
    };
    assert_ne!(said_at(1), said);
    fs::write(&filed, said_at(1_700_000_001)).unwrap();
    samrr.press("ctrl-r");
    samrr.wait_until(|main, cx| !main.library().read(cx).is_loading());
    assert_eq!(samrr.shown(), ["Bell", "Cobalt", "Amber"]);
    fs::write(&filed, said_at(4_000_000_000)).unwrap();
    samrr.press("ctrl-r");
    samrr.wait_until(|main, cx| !main.library().read(cx).is_loading());
    assert_eq!(samrr.shown(), ["Cobalt", "Amber", "Bell"]);

    // And nothing is known of somebody else, whatever the one before did.
    samrr.open_game(1);
    samrr.unlock(&[0, 1, 2, 3]);
    samrr.press("ctrl-s");
    samrr.wait_for_game(1);
    samrr.click("back");
    assert_eq!(samrr.shown(), ["Amber", "Cobalt", "Bell"]);
    misbehave(&root, "other-account");
    fs::write(&filed, said).unwrap();
    samrr.press("ctrl-r");
    samrr.wait_until(|main, cx| !main.library().read(cx).is_loading());
    assert_eq!(samrr.shown(), ["Amber", "Bell", "Cobalt"]);
}

#[gpui_kit::test]
fn everything_that_finds_a_game_is_in_the_narrowest_window(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.resize(900., 540.);

    for id in ["library-order", "reload-library", "unmanageable"] {
        let bounds = samrr.find(id).bounds();

        assert!(
            bounds.right() <= px(900.),
            "{id} ends at {:?}",
            bounds.right()
        );
        assert!(bounds.left() >= px(0.), "{id}");
    }
}

#[gpui_kit::test]
fn tells_what_there_is_to_know_about_a_game(cx: &mut TestAppContext) {
    let about = FakeDetails {
        developer: "Small House".to_owned(),
        publisher: "Big House".to_owned(),
        released: 1_600_000_000,
        genres: vec![25, 23],
        reviews: 92,
    };
    let steam = FakeSteam::new(&[FakeApp::game(1, "Amber")
        .with_achievement(FakeAchievement::new("A", "One", "").unlocked(1))
        .with_achievement(FakeAchievement::new("B", "Two", ""))
        .for_systems("windows,linux")
        .played(90, 1_700_000_000)
        .about(about)]);
    let mut samrr = Samrr::open_on(cx, steam, computer());

    samrr.act(|window, cx| window.hover(("app", 1_u32), cx));
    samrr.click(("info", 1_u32));
    samrr.wait_until_there("info.developer");
    for (about, said) in [
        ("info.developer", "Small House"),
        ("info.publisher", "Big House"),
        ("info.genres", "Adventure, Indie"),
        ("info.systems", "Windows, Linux"),
        ("info.reviews", "92% positive"),
        ("achievements", "1 of 2 unlocked"),
        ("info.played", "1.5 h"),
        ("info.number", "1"),
    ] {
        assert_eq!(samrr.text(about), said, "{about}");
    }
    let (info, picture) = (samrr.find("info"), samrr.find("info-picture"));
    let (info, picture) = (info.bounds(), picture.bounds());
    assert_eq!(
        (picture.left(), picture.right()),
        (info.left(), info.right())
    );
    assert!(samrr.text("info.released").ends_with("Sep 2020"));
    assert!(samrr.text("info.last_played").ends_with("Nov 2023"));

    samrr.click("info-store");
    let store = Some("https://store.steampowered.com/app/1/");
    assert_eq!(samrr.opened().as_deref(), store);
    samrr.click("info-steam");
    let details = Some("steam://nav/games/details/1");
    assert_eq!(samrr.opened().as_deref(), details);

    samrr.click("info-open");
    samrr.wait_for_game(1);

    // From there it says what Steam said last, and needs no button to open it.
    samrr.unlock(&[1]);
    samrr.press("ctrl-s");
    samrr.wait_for_game(1);
    samrr.choose("About this game");
    samrr.let_time_pass();
    assert_eq!(samrr.text("achievements"), "2 of 2 unlocked");
    assert!(!samrr.is_there("info-open"));
}

#[gpui_kit::test]
fn tells_of_a_game_only_what_is_known(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);

    samrr.act(|window, cx| window.hover(("app", KEEP), cx));
    samrr.click(("info", KEEP));

    assert_eq!(samrr.text("info.number"), KEEP.to_string());
    assert!(!samrr.is_there("info.developer"));
    assert!(!samrr.is_there("info.reviews"));
}

/// A game of whose achievements it is known how many players have them, but for one.
fn rare() -> FakeSteam {
    let one = |id: &str| FakeAchievement::new(id, id, "");

    FakeSteam::new(&[FakeApp::game(KEEP, "Lantern Keep")
        .with_achievement(one("Common").had_by(81.))
        .with_achievement(one("Unknown"))
        .with_achievement(one("Rare").had_by(0.44))])
}

#[gpui_kit::test]
fn says_how_many_players_have_an_achievement(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open_on(cx, rare(), computer());
    samrr.open_game(KEEP);
    samrr.wait_until(|main, cx| {
        let editor = main.game().unwrap().read(cx).editor().unwrap();

        editor.game().achievements[0].rarity.is_some()
    });
    let players =
        |samrr: &mut Samrr<'_>| [0, 1, 2].map(|place: usize| samrr.text(("rarity", place)));
    assert_eq!(players(&mut samrr), ["81.0%", "", "0.4%"]);

    samrr.click("order");
    samrr.click_label("Rarest first");
    let tops = [2, 0, 1].map(|place: usize| samrr.find(("achievement", place)).bounds().top());
    assert!(tops.is_sorted(), "{tops:?}");
    assert!(samrr.hover("players"));

    // It is still known once something was stored, and there is no room for it everywhere.
    samrr.unlock(&[0]);
    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);
    assert_eq!(players(&mut samrr), ["81.0%", "", "0.4%"]);
    samrr.press("ctrl-r");
    samrr.wait_for_game(KEEP);
    assert_eq!(players(&mut samrr), ["81.0%", "", "0.4%"]);
    samrr.resize(900., 540.);
    assert!(!samrr.is_there("players"));
}

#[gpui_kit::test]
fn a_game_stays_open_when_nobody_can_say_how_many_players_have_it(cx: &mut TestAppContext) {
    let steam = FakeSteam::with_options(&apps(), &["ends-at-percentages"]);
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.open_game(KEEP);

    // Another one is started for what is asked next.
    samrr.unlock(&[0]);
    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);

    samrr.game(|game| {
        assert_eq!(game.error(), None);
        assert_eq!(game.change_count(), 0);
        assert!(game.editor().unwrap().is_unlocked(0));
    });
}

#[gpui_kit::test]
fn a_game_is_exported_as_a_table(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    let file = samrr.computer.path().join("keep.csv");

    samrr.choose("Export as a table…");
    samrr.answer_new_file(Some(file.clone()));
    samrr.wait_for_notifications(1);
    let table = fs::read_to_string(file).unwrap();
    assert!(
        table.contains("\nAchievement,LAMP,First light,Light a lamp,no,"),
        "{table}"
    );
    assert!(
        table.contains("\nStatistic,Lamps,Lamps lit,,,,,3"),
        "{table}"
    );

    let nowhere = samrr.computer.path().join("no/keep.csv");
    samrr.choose("Export as a table…");
    samrr.answer_new_file(Some(nowhere));
    samrr.wait_for_notifications(2);
}

#[gpui_kit::test]
fn speaks_the_language_of_the_system_until_another_is_chosen(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open_in(cx, "fr-FR", FakeSteam::new(&apps()));
    assert_eq!(samrr.text("library-count"), "2 sur 4 applications");
    samrr.click("settings");
    samrr.let_time_pass();

    // It has a line of its own, which says which one that of the system is.
    assert_eq!(
        samrr.find("language").label(),
        Some("Langue: Système (Français)")
    );
    let below = |samrr: &mut Samrr, one: &'static str, other: &'static str| {
        samrr.find(one).bounds().top() >= samrr.find(other).bounds().bottom()
    };
    assert!(below(&mut samrr, "language", "appearance-dark"));
    assert!(below(&mut samrr, "place-program", "language"));

    samrr.click("language");
    samrr.click_label("Deutsch");
    samrr.let_time_pass();
    assert_eq!(samrr.find("language").label(), Some("Sprache: Deutsch"));
    assert_eq!(samrr.text("dialog-title"), "Einstellungen");
    assert_eq!(samrr.text("library-count"), "2 von 4 Apps");
    assert!(
        samrr
            .read("app/samrr-data/settings.json")
            .contains("\"language\": \"german\"")
    );
    // The first of them is what the system speaks, as it is with the colors.
    samrr.click("language");
    samrr.press("down");
    samrr.press("enter");
    samrr.let_time_pass();
    assert_eq!(samrr.text("library-count"), "2 sur 4 applications");
}

#[gpui_kit::test]
fn a_language_from_the_right_turns_everything_around(cx: &mut TestAppContext) {
    let sides = |samrr: &mut Samrr<'_>, one: &'static str, other: &'static str| {
        let left = |samrr: &mut Samrr<'_>, id| samrr.find(id).bounds().left();

        left(samrr, one) < left(samrr, other)
    };
    let mut samrr = Samrr::open_in(cx, "ar", FakeSteam::new(&apps()));
    assert!(sides(&mut samrr, "library-order", "search-library"));
    samrr.open_game(KEEP);
    assert!(sides(&mut samrr, "changes", "search-achievements"));
    assert!(sides(&mut samrr, "more", "back"));
    drop(samrr);

    let mut samrr = Samrr::open_in(cx, "it", FakeSteam::new(&apps()));
    assert!(sides(&mut samrr, "search-library", "library-order"));
    samrr.open_game(KEEP);
    assert!(sides(&mut samrr, "search-achievements", "changes"));
    assert!(sides(&mut samrr, "back", "more"));
}

#[gpui_kit::test]
fn everything_has_its_place_in_every_language(cx: &mut TestAppContext) {
    for language in Language::ALL {
        let mut samrr = Samrr::open_in(cx, language.code(), FakeSteam::new(&apps()));
        samrr.resize(900., 540.);
        let inside = |samrr: &mut Samrr<'_>, ids: &[&'static str]| {
            for id in ids {
                let bounds = samrr.find(*id).bounds();

                assert!(
                    bounds.left() >= px(0.) && bounds.right() <= px(900.),
                    "{language:?}: {id} is at {bounds:?}"
                );
            }
        };

        inside(
            &mut samrr,
            &[
                "library-order",
                "reload-library",
                "unmanageable",
                "search-library",
            ],
        );
        samrr.open_game(KEEP);
        inside(&mut samrr, &BAR);
        inside(
            &mut samrr,
            &[
                "unlock",
                "lock",
                "search-achievements",
                "status",
                "order",
                "store",
            ],
        );
        samrr.unlock(&[0]);
        samrr.click("settings");
        samrr.let_time_pass();
        inside(
            &mut samrr,
            &["surface", "language", "appearance-dark", "tip", "sponsor"],
        );
    }
}

#[gpui_kit::test]
fn asks_and_tells_from_the_right_as_well(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open_in(cx, "ar", FakeSteam::new(&apps()));
    samrr.open_game(KEEP);
    let file = samrr.computer.path().join("keep.json");

    // What is asked before a date is lost, which breaks into lines word by word.
    samrr.lock(&[1]);
    samrr.press("ctrl-s");
    samrr.let_time_pass();
    let asked = samrr.find("alert-text").bounds();
    let title = samrr.find("alert-title").bounds();
    assert!(asked.size.height > px(30.), "{asked:?}");
    assert_eq!(asked.right(), title.right());
    samrr.click_label("إلغاء");
    samrr.let_time_pass();
    samrr.click("discard");

    // And what is said in passing, at the side where nothing is stored.
    samrr.choose("نسخ احتياطي…");
    samrr.answer_new_file(Some(file));
    samrr.wait_for_notifications(1);
    samrr.let_time_pass();
    let said = samrr.find("passing").bounds();
    assert!(
        said.left() > samrr.find("changes").bounds().right(),
        "{said:?}"
    );
}

#[gpui_kit::test]
fn what_went_wrong_is_said_in_the_language_that_is_spoken(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open_in(cx, "de", FakeSteam::new(&apps()));

    samrr.write("999");
    samrr.press("enter");
    samrr.wait_until(|main, cx| main.library().read(cx).not_found().is_some());

    assert!(samrr.says("Das angemeldete Konto besitzt es nicht."));
}

#[gpui_kit::test]
fn what_was_stored_is_said_in_a_language_that_is_chosen_later(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.unlock(&[0]);
    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);
    assert_eq!(samrr.text("stored-text"), "1 change stored in Steam.");

    samrr.click("settings");
    samrr.click("language");
    samrr.click_label("Deutsch");
    samrr.press("escape");
    samrr.let_time_pass();

    assert_eq!(
        samrr.text("stored-text"),
        "1 Änderung in Steam gespeichert."
    );
}

#[gpui_kit::test]
fn a_row_of_a_menu_can_be_clicked_all_over(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.click("library-order");

    let row = samrr.find("Last played").bounds();
    let hand = samrr.find("Last played-hand").bounds();
    assert!(
        hand.left() < row.left() && hand.right() > row.right(),
        "{hand:?} on {row:?}"
    );
    assert!(
        hand.top() < row.top() && hand.bottom() > row.bottom(),
        "{hand:?} on {row:?}"
    );
}
