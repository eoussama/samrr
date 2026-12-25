//! What a player does in the window, and what comes of it in Steam.

mod common;

use common::{KEEP, Samrr, TIDE, UNLISTED, apps, computer};
use gpui_kit::TestAppContext;
use gpui_kit::component::ActiveTheme as _;
use samrr_agent::AgentErrorKind;
use samrr_core::StatValue;
use samrr_fake_steam::{FakeAchievement, FakeApp, FakeSteam};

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

    samrr.press("ctrl-a");
    samrr.press("backspace");
    samrr.click("status");
    samrr.click_label("Unlocked");
    assert!(samrr.is_there(("achievement", 1_usize)));
    assert!(!samrr.is_there(("achievement", 0_usize)));
}

#[gpui_kit::test]
fn opens_an_app_by_its_number_when_the_list_does_not_have_it(cx: &mut TestAppContext) {
    let steam = FakeSteam::new(&apps());
    let state = steam.install().root().join("state.txt");
    let known = std::fs::read_to_string(&state).unwrap();
    std::fs::write(
        &state,
        format!("{known}app\t{UNLISTED}\ndata\t{UNLISTED}\tname\tOld one\n"),
    )
    .unwrap();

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
    samrr.lock(&[1]);

    samrr.click("store");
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
        samrr.press("ctrl-s");
        samrr.press(key);
        samrr.let_time_pass();

        assert!(!samrr.is_there("ok"), "{key}");
        assert!(samrr.is_unlocked_in_steam(1), "{key}");
        assert_eq!(samrr.game(unstored), 1, "{key}");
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

    samrr.click(("stat-value", 0_usize));
    samrr.press("ctrl-a");
    samrr.write("400");
    assert_eq!(samrr.game(unstored), 0);
    assert!(samrr.is_there(("store-warning", 0_usize)));

    // Taking it back empties the field of it too.
    samrr.click(("undo-stat", 0_usize));
    assert!(!samrr.is_there(("store-warning", 0_usize)));

    samrr.click(("stat-value", 0_usize));
    samrr.press("ctrl-a");
    samrr.write("40");
    assert_eq!(samrr.game(unstored), 1);
    assert!(samrr.is_there(("drop-stat", 0_usize)));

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

    samrr.press(if cfg!(target_os = "macos") {
        "cmd-["
    } else {
        "alt-left"
    });
    assert!(!samrr.is_a_game_open());
    assert_eq!(samrr.shown(), ["Lantern Keep", "Tidebreaker"]);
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

#[gpui_kit::test]
fn games_are_chosen_with_the_arrow_keys(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);

    // On the page they are beside each other, and the field that searches has the focus.
    samrr.press("down");
    samrr.press("right");
    samrr.press("enter");
    samrr.wait_for_game(TIDE);

    // In the menu they are under each other.
    samrr.press("ctrl-k");
    samrr.press("down");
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

    samrr.click("reset");
    samrr.click_label("Reset statistics");
    samrr.wait_for_game(KEEP);
    assert!(samrr.is_unlocked_in_steam(1));

    samrr.click("reset");
    samrr.click("reset-achievements");
    samrr.click_label("Reset and lock all");
    samrr.wait_for_game(KEEP);
    assert!(!samrr.is_unlocked_in_steam(1));
}

#[gpui_kit::test]
fn what_steam_refuses_is_said_and_kept(cx: &mut TestAppContext) {
    let steam = FakeSteam::with_options(&apps(), &["reject-store"]);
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
fn waits_for_steam_to_be_started(cx: &mut TestAppContext) {
    let steam = FakeSteam::with_options(&apps(), &["no-user"]);
    let root = steam.install().root().to_path_buf();
    let mut samrr = Samrr::open_on(cx, steam, computer());

    assert!(samrr.is_there("try-again"));

    FakeSteam::install_in(&root, &apps(), &[]).unwrap();
    samrr.click("try-again");
    samrr.wait_until(|main, cx| !main.library().read(cx).shown(cx).is_empty());

    assert!(!samrr.is_there("try-again"));
}

#[gpui_kit::test]
fn remembers_which_kinds_are_shown(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);

    samrr.click("Demos");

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
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("settings.json"), r#"{ "kinds": ["demo"] }"#).unwrap();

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
}

#[gpui_kit::test]
fn keeps_everything_beside_itself_until_told_otherwise(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.click("Demos");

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
}

#[gpui_kit::test]
fn a_folder_that_cannot_be_used_leaves_everything_where_it_is(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    let gone = samrr.computer.path().join("gone");

    samrr.click("settings");
    samrr.click("place-folder");
    samrr.answer_folder(Some(gone));
    samrr.wait_until_moved();

    assert!(samrr.is_there("files-problem"));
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

    let mut samrr = Samrr::open_on(cx, FakeSteam::new(&apps()), computer);

    assert_eq!(samrr.shown(), ["Lantern Keep", "Tidebreaker"]);
    // What says so slides in over the title bar, and settles below it.
    samrr.let_time_pass();
    samrr.click("settings");
    assert!(samrr.is_there("files-problem"));
    assert!(samrr.read("app/samrr-location.json").contains("/no/disk"));
}

#[gpui_kit::test]
fn the_title_bar_does_not_take_the_clicks_of_what_is_in_it(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    assert!(samrr.is_reached_through("title-bar"));

    for button in [
        "back",
        "switch-game",
        "reload-game",
        "show-in-steam",
        "reset",
        "settings",
    ] {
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
    for button in [
        "back",
        "switch-game",
        "reload-game",
        "show-in-steam",
        "reset",
        "settings",
    ] {
        let (left, right) = samrr.sides(button);

        assert!(left >= taken, "{button} starts at {left}, before {taken}");
        assert!(right <= width, "{button} ends at {right}");
        taken = right;
    }
}

#[gpui_kit::test]
fn shows_where_everything_will_be_while_steam_is_asked(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    assert!(!samrr.is_there("library-loading"));

    samrr.click(("app", KEEP));
    assert!(samrr.is_there("game-loading"));

    // What does not depend on the game is there already, and works.
    samrr.click_label("Statistics");
    samrr.click_label("Achievements");
    assert!(samrr.is_there("changes"));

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
    }
}

#[gpui_kit::test]
fn says_which_samrr_it_is_and_who_made_it(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.click("settings");
    assert!(samrr.is_there("version"));

    for (link, address) in [
        ("author", "https://ouss.es"),
        ("tip", "https://to.ouss.es/tip"),
        ("sponsor", "https://github.com/sponsors/eoussama"),
    ] {
        samrr.click(link);
        assert_eq!(samrr.cx.opened_url().as_deref(), Some(address));
    }
}

/// How many changes of a game are not stored.
fn unstored(game: &samrr_desktop::GameView) -> usize {
    game.change_count()
}
