//! What a player does in the window, and what comes of it in Steam.

mod common;

use common::{KEEP, Samrr, TIDE, UNLISTED, apps, computer};
use gpui_kit::TestAppContext;
use samrr_agent::AgentErrorKind;
use samrr_core::StatValue;
use samrr_fake_steam::{FakeApp, FakeSteam};

#[gpui_kit::test]
fn shows_the_games_and_searches_them(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);

    assert_eq!(samrr.shown(), ["Lantern Keep", "Tidebreaker"]);

    samrr.press("ctrl-l");
    samrr.write("tide");
    assert_eq!(samrr.shown(), ["Tidebreaker"]);

    samrr.press("enter");
    samrr.wait_for_game(TIDE);
}

#[gpui_kit::test]
fn finds_nothing_without_a_fuss(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);

    samrr.press("ctrl-l");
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

    samrr.press("ctrl-l");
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
fn stores_what_was_changed_and_nothing_before(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    assert!(!samrr.is_there("store-bar"));

    samrr.click(("achievement", 0_usize));
    samrr.click(("achievement", 1_usize));

    assert_eq!(samrr.game(unstored), 2);
    assert!(!samrr.is_unlocked_in_steam(0));
    assert!(samrr.is_there("store-bar"));

    samrr.click("store");
    samrr.wait_for_game(KEEP);

    assert!(samrr.is_unlocked_in_steam(0));
    assert!(!samrr.is_unlocked_in_steam(1));
    assert_eq!(samrr.game(unstored), 0);
    assert!(!samrr.is_there("store-bar"));
}

#[gpui_kit::test]
fn the_keyboard_is_enough(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);

    samrr.press("ctrl-l");
    samrr.write("keep");
    samrr.press("enter");
    samrr.wait_for_game(KEEP);

    samrr.click(("achievement", 0_usize));
    samrr.press("ctrl-s");
    samrr.wait_for_game(KEEP);

    assert!(samrr.is_unlocked_in_steam(0));
}

#[gpui_kit::test]
fn a_protected_achievement_stays_as_it_is(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    samrr.click(("achievement", 3_usize));

    assert_eq!(samrr.game(unstored), 0);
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
fn changes_only_the_achievements_that_are_shown(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    samrr.press("ctrl-f");
    samrr.write("s");
    samrr.press("backspace");
    samrr.write("secret");
    samrr.click("change-shown");
    samrr.click_label("Unlock 1 achievement");

    assert_eq!(samrr.game(unstored), 1);
    assert!(samrr.game(|game| game.editor().unwrap().is_unlocked(2)));
}

#[gpui_kit::test]
fn a_statistic_changes_only_when_asked_to_and_within_its_limits(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.click_label("Statistics  2");

    // The field takes nothing before the switch says so.
    samrr.click(("stat-value", 0_usize));
    samrr.write("4");
    assert_eq!(samrr.game(unstored), 0);

    samrr.click("edit-stats");
    samrr.click(("stat-value", 0_usize));
    samrr.press("ctrl-a");
    samrr.write("400");

    assert_eq!(samrr.game(unstored), 0);
    assert!(samrr.is_there("store-bar"));

    samrr.press("ctrl-a");
    samrr.write("40");
    assert_eq!(samrr.game(unstored), 1);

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
    samrr.click(("achievement", 0_usize));

    samrr.click(("app", TIDE));
    samrr.click_label("Keep editing");
    assert_eq!(samrr.game(|game| game.app().id), KEEP);
    assert_eq!(samrr.game(unstored), 1);

    samrr.click(("app", TIDE));
    samrr.click_label("Discard changes");
    samrr.wait_for_game(TIDE);
}

#[gpui_kit::test]
fn closing_with_changes_asks_first(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);
    samrr.click(("achievement", 0_usize));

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
    samrr.click(("achievement", 0_usize));
    samrr.click(("app", TIDE));

    samrr.press("ctrl-s");
    samrr.click_label("Keep editing");

    assert_eq!(samrr.game(unstored), 1);
    assert!(!samrr.is_unlocked_in_steam(0));
}

#[gpui_kit::test]
fn a_reset_asks_first(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.open_game(KEEP);

    samrr.click("more");
    samrr.click_label("Reset statistics and achievements…");
    assert!(samrr.is_unlocked_in_steam(1));

    samrr.click_label("Reset everything");
    samrr.wait_for_game(KEEP);

    assert!(!samrr.is_unlocked_in_steam(1));
}

#[gpui_kit::test]
fn what_steam_refuses_is_said_and_kept(cx: &mut TestAppContext) {
    let steam = FakeSteam::with_options(&apps(), &["reject-store"]);
    let mut samrr = Samrr::open_on(cx, steam, computer());
    samrr.open_game(KEEP);

    samrr.click(("achievement", 0_usize));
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

    samrr.click("kinds");
    samrr.click_label("Demos");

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
        .map(|id| FakeApp::game(id, &format!("Game {id:04}")))
        .collect();
    let mut samrr = Samrr::open_on(cx, FakeSteam::new(&many), computer());

    assert_eq!(samrr.shown().len(), 2_000);
    assert!(samrr.is_there(("app", 1_u32)));
    assert!(!samrr.is_there(("app", 1_900_u32)));
}

#[gpui_kit::test]
fn keeps_everything_beside_itself_until_told_otherwise(cx: &mut TestAppContext) {
    let mut samrr = Samrr::open(cx);
    samrr.click("kinds");
    samrr.click_label("Demos");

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

    assert!(samrr.is_reached_through("title-bar"));
    assert!(!samrr.is_reached_through("settings"));
}

/// How many changes of a game are not stored.
fn unstored(game: &samrr_desktop::GameView) -> usize {
    game.change_count()
}
