//! What each command prints and changes, with the fake Steam.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use samrr_fake_steam::{FakeAchievement, FakeApp, FakeStat, FakeStatValue, FakeSteam, STEAM_ID};

/// The apps of the tests.
fn apps() -> [FakeApp; 4] {
    [
        FakeApp::game(10, "Lantern Keep")
            .with_achievement(FakeAchievement::new("LAMP", "First light", "Light a lamp"))
            .with_achievement(FakeAchievement::new("SECRET", "Secret", "Find it").hidden())
            .with_achievement(FakeAchievement::new("GUARDED", "Guarded", "").protected())
            .with_stat(
                FakeStat::new("Lamps", "Lamps lit", FakeStatValue::Integer(3)).between(0, 100),
            )
            .with_stat(FakeStat::new("Depth", "Depth", FakeStatValue::Float(-1.5))),
        FakeApp::game(20, "Tidebreaker").with_achievement(FakeAchievement::new(
            "SAIL",
            "Set sail",
            "Leave the harbor",
        )),
        FakeApp::game(30, "Lantern Keep Demo").of_kind("Demo"),
        FakeApp::game(40, "Lantern Keep Server"),
    ]
}

/// The program in a folder of its own beside `steam`, as it writes beside itself what it changes.
fn program(steam: &FakeSteam) -> PathBuf {
    let original = Path::new(env!("CARGO_BIN_EXE_samrr-cli"));
    let folder = steam.install().root().join("samrr");
    let program = folder.join(original.file_name().unwrap());

    if !program.exists() {
        fs::create_dir_all(&folder).unwrap();
        // The same file under another name takes no room, but has to be on the same disk.
        fs::hard_link(original, &program)
            .or_else(|_| fs::copy(original, &program).map(drop))
            .unwrap();
    }

    program
}

/// Run a command on `steam`.
fn run(steam: &FakeSteam, arguments: &[&str]) -> Output {
    Command::new(program(steam))
        .args(arguments)
        .envs(steam.environment())
        .output()
        .unwrap()
}

/// What a command that succeeds prints.
fn succeed(steam: &FakeSteam, arguments: &[&str]) -> String {
    let output = run(steam, arguments);
    let printed = String::from_utf8(output.stdout).unwrap();

    assert!(
        output.status.success(),
        "{arguments:?} failed: {}",
        String::from_utf8_lossy(&output.stderr),
    );

    printed
}

/// What a command that fails says about it.
fn fail(steam: &FakeSteam, arguments: &[&str]) -> String {
    let output = run(steam, arguments);

    assert!(!output.status.success(), "{arguments:?} succeeded");

    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn lists_games() {
    let steam = FakeSteam::new(&apps());

    assert_eq!(
        succeed(&steam, &["games"]),
        "        10  Lantern Keep\n        20  Tidebreaker\n"
    );
    assert_eq!(
        succeed(&steam, &["games", "--search", "tide"]),
        "        20  Tidebreaker\n"
    );

    let all = succeed(&steam, &["games", "--all"]);
    assert!(all.contains("Lantern Keep Demo"));
    assert!(all.contains("Lantern Keep Server"));
}

#[test]
fn prints_json_that_reads_back() {
    let steam = FakeSteam::new(&apps());

    let games: serde_json::Value =
        serde_json::from_str(&succeed(&steam, &["games", "--json"])).unwrap();
    let game: serde_json::Value =
        serde_json::from_str(&succeed(&steam, &["show", "10", "--json"])).unwrap();

    assert_eq!(games[1]["name"], "Tidebreaker");
    assert_eq!(game["achievements"][0]["id"], "LAMP");
}

#[test]
fn shows_a_game_without_giving_a_secret_away() {
    let shown = succeed(&FakeSteam::new(&apps()), &["show", "10"]);

    assert_eq!(
        shown,
        "Achievements: 0 of 3 unlocked\n\
         \x20 [ ] LAMP  First light: Light a lamp\n\
         \x20 [ ] SECRET  Secret (hidden)\n\
         \x20 [ ] GUARDED  Guarded (protected)\n\
         \n\
         Statistics:\n\
         \x20 Lamps = 3  Lamps lit (at least 0, at most 100)\n\
         \x20 Depth = -1.5  Depth\n",
    );
}

#[test]
fn unlocks_and_locks_achievements() {
    let steam = FakeSteam::new(&apps());

    let unlocked = succeed(&steam, &["unlock", "10", "LAMP", "SECRET"]);
    assert!(unlocked.contains("2 of 3 unlocked"));
    assert!(unlocked.contains("Stored 2 changes."));

    assert!(succeed(&steam, &["show", "10"]).contains("[x] LAMP"));

    // The date goes with it, so that is asked for twice.
    assert!(
        fail(&steam, &["lock", "10", "LAMP"]).contains("unlock date of 1 achievement for good")
    );
    assert!(succeed(&steam, &["show", "10"]).contains("[x] LAMP"));
    assert!(succeed(&steam, &["lock", "10", "LAMP", "--yes"]).contains("Stored 1 change."));
    assert!(succeed(&steam, &["lock", "10", "LAMP"]).contains("nothing to change"));
}

#[test]
fn unlocks_everything_but_what_is_protected() {
    let steam = FakeSteam::new(&apps());

    let output = run(&steam, &["unlock", "10", "--all"]);

    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("2 of 3 unlocked"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Left out 1"));

    // Where nothing is protected, nothing is said about it.
    let output = run(&steam, &["unlock", "20", "--all"]);
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
}

#[test]
fn refuses_achievements_it_cannot_change() {
    let steam = FakeSteam::new(&apps());

    assert!(
        fail(&steam, &["unlock", "10", "GUARDED"])
            .contains("GUARDED: this achievement is protected")
    );
    assert!(fail(&steam, &["unlock", "10", "NONE"]).contains("no achievement NONE"));
    assert!(fail(&steam, &["unlock", "10"]).contains("required"));
}

#[test]
fn sets_a_statistic_within_its_limits() {
    let steam = FakeSteam::new(&apps());

    assert!(succeed(&steam, &["set-stat", "10", "Lamps", "7"]).contains("Lamps = 7"));
    assert!(succeed(&steam, &["set-stat", "10", "Depth", "-2.5"]).contains("Depth = -2.5"));
    assert!(
        fail(&steam, &["set-stat", "10", "Lamps", "101"]).contains("Lamps cannot be more than 100")
    );
    assert!(fail(&steam, &["set-stat", "10", "None", "1"]).contains("no statistic None"));
}

#[test]
fn resets_only_when_it_is_sure() {
    let steam = FakeSteam::new(&apps());
    succeed(&steam, &["unlock", "10", "LAMP"]);

    assert!(fail(&steam, &["reset", "10"]).contains("--yes"));
    assert!(succeed(&steam, &["show", "10"]).contains("Lamps = 3"));

    let reset = succeed(&steam, &["reset", "10", "--yes"]);
    assert!(reset.contains("Lamps = 0"));
    assert!(reset.contains("[x] LAMP"));

    assert!(succeed(&steam, &["reset", "10", "--achievements", "--yes"]).contains("[ ] LAMP"));
}

#[test]
fn the_doctor_finds_steam_and_keeps_the_account_to_itself() {
    let steam = FakeSteam::new(&apps());

    let printed = succeed(&steam, &["doctor"]);

    assert!(printed.contains("Everything Samrr needs is there."));
    assert!(printed.contains("Apps         4"));
    assert!(!printed.contains(&STEAM_ID.to_string()));
}

#[test]
fn the_doctor_says_what_is_wrong() {
    let steam = FakeSteam::with_options(&apps(), &["no-user"]);

    let said = fail(&steam, &["doctor"]);

    assert!(said.contains("Steam is not running"));
    assert!(said.contains("Start Steam, sign in"));
}

#[test]
fn being_read_only_in_part_is_no_failure() {
    let steam = FakeSteam::new(&apps());

    let mut child = Command::new(env!("CARGO_BIN_EXE_samrr-cli"))
        .args(["games", "--all"])
        .envs(steam.environment())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();

    // Whoever reads what it prints is gone before it prints anything.
    drop(child.stdout.take());

    assert!(child.wait().unwrap().success());
}

#[test]
fn locks_every_achievement_there_is() {
    let steam = FakeSteam::new(&apps());

    succeed(&steam, &["unlock", "10", "--all"]);
    assert!(fail(&steam, &["lock", "10", "--all"]).contains("the unlock date of 2 achievements"));

    assert!(succeed(&steam, &["lock", "10", "--all", "--yes"]).contains("0 of 3 unlocked"));
}

#[test]
fn says_which_rules_a_statistic_has() {
    let grows = FakeStat::new("Wins", "Wins", FakeStatValue::Integer(1)).increment_only();
    let guarded = FakeStat::new("Rank", "Rank", FakeStatValue::Integer(7)).protected();
    let steam = FakeSteam::new(&[FakeApp::game(10, "Lantern Keep")
        .with_stat(grows)
        .with_stat(guarded)]);

    let shown = succeed(&steam, &["show", "10"]);

    assert!(shown.contains("Wins = 1  Wins (can only grow)"), "{shown}");
    assert!(shown.contains("Rank = 7  Rank (protected)"), "{shown}");
}

#[test]
fn says_when_the_list_may_be_short_and_when_steam_is_offline() {
    let steam = FakeSteam::with_options(&apps(), &["offline"]);
    std::fs::remove_dir_all(steam.install().app_info_parts()).unwrap();

    let printed = succeed(&steam, &["doctor"]);

    assert!(printed.contains("Connection   offline"));
    assert!(printed.contains("Some apps may be missing"));

    let listed = run(&steam, &["games"]);
    let warned = String::from_utf8(listed.stderr).unwrap();
    assert!(warned.contains("Some apps may be missing"));
}

// A place where nothing can be written to for lack of room is only known on Linux.
#[cfg(target_os = "linux")]
#[test]
fn says_when_what_it_prints_goes_nowhere() {
    let steam = FakeSteam::new(&apps());

    let output = Command::new(env!("CARGO_BIN_EXE_samrr-cli"))
        .arg("games")
        .envs(steam.environment())
        .stdout(std::fs::File::create("/dev/full").unwrap())
        .output()
        .unwrap();

    assert!(!output.status.success());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("No space left")
    );
}

#[test]
fn a_game_with_no_statistics_does_not_speak_of_them() {
    let shown = succeed(&FakeSteam::new(&apps()), &["show", "20"]);

    assert_eq!(
        shown,
        "Achievements: 0 of 1 unlocked\n  [ ] SAIL  Set sail: Leave the harbor\n",
    );
}

#[test]
fn the_doctor_looks_where_the_system_puts_steam() {
    let nowhere = std::env::temp_dir().join("samrr-there-is-no-home");

    let output = Command::new(env!("CARGO_BIN_EXE_samrr-cli"))
        .arg("doctor")
        .env_remove("SAMRR_STEAM_ROOT")
        .env_remove("SAMRR_STEAM_CLIENT")
        .env_remove("XDG_DATA_HOME")
        .env("HOME", &nowhere)
        .output()
        .unwrap();
    let printed = String::from_utf8(output.stdout).unwrap();

    assert!(!printed.contains("is set to"));
    if cfg!(unix) {
        assert!(!output.status.success());
        assert!(
            printed.contains(&format!("[ ] {}", nowhere.display())),
            "{printed}"
        );
    }
}

#[test]
fn prints_nothing_a_terminal_would_act_on() {
    let steam = FakeSteam::new(
        &[
            FakeApp::game(10, "Lantern\u{1b}[2J Keep").with_achievement(FakeAchievement::new(
                "LAMP",
                "First\u{7} light",
                "Light a lamp",
            )),
        ],
    );

    assert_eq!(succeed(&steam, &["games"]), "        10  Lantern[2J Keep\n");
    assert!(succeed(&steam, &["show", "10"]).contains("LAMP  First light: Light a lamp"));

    let refused = fail(&steam, &["unlock", "10", "LAMP\u{1b}[2J"]);
    assert_eq!(refused, "error: this game has no achievement LAMP[2J\n");

    // Written as JSON it is all there, and harmless.
    let games = succeed(&steam, &["games", "--json"]);
    assert!(games.contains(r"Lantern\u001b[2J Keep"));
}

#[test]
fn says_what_steam_took_back() {
    let steam = FakeSteam::with_options(&apps(), &["reject-store"]);

    let output = run(&steam, &["set-stat", "10", "Lamps", "4"]);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Stored 0 changes."));
    assert!(String::from_utf8_lossy(&output.stderr).contains("took back 1 of what was changed"));
}

#[test]
fn goes_back_to_where_a_backup_was_saved() {
    let steam = FakeSteam::new(&apps());
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("keep.json");
    let file = file.to_str().unwrap();

    assert_eq!(
        succeed(&steam, &["backup", "10", file]),
        format!("Saved as {file}.\n"),
    );
    assert!(fail(&steam, &["backup", "10", file]).contains("there is a file at"));

    succeed(&steam, &["set-stat", "10", "Lamps", "7"]);
    assert!(succeed(&steam, &["restore", "10", file]).contains("Lamps = 3"));
    let again = run(&steam, &["restore", "10", file]);
    assert!(String::from_utf8_lossy(&again.stdout).contains("nothing to change"));
    assert_eq!(String::from_utf8_lossy(&again.stderr), "");

    // What was unlocked since then is locked only when that is sure.
    succeed(&steam, &["unlock", "10", "LAMP"]);
    assert!(fail(&steam, &["restore", "10", file]).contains("add --yes"));
    assert!(succeed(&steam, &["restore", "10", file, "--yes"]).contains("0 of 3 unlocked"));

    // It is of one game, and of no other.
    assert!(fail(&steam, &["restore", "20", file]).contains("this backup is of Lantern Keep"));
}

#[test]
fn says_what_of_a_backup_does_not_go_back() {
    let steam = FakeSteam::new(&apps());
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("keep.json");
    let file = file.to_str().unwrap();
    succeed(&steam, &["backup", "10", file]);

    // The game is another one since.
    let changed = FakeApp::game(10, "Lantern Keep").with_achievement(FakeAchievement::new(
        "LAMP",
        "First light",
        "Light a lamp",
    ));
    let output = run(&FakeSteam::new(&[changed]), &["restore", "10", file]);

    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Left out 4"));
}

#[test]
fn shows_a_game_also_when_nobody_says_how_many_players_have_it() {
    let steam = FakeSteam::with_options(&apps(), &["ends-at-percentages"]);

    assert!(succeed(&steam, &["show", "10"]).contains("LAMP  First light"));
}

#[test]
fn lists_what_was_changed() {
    let steam = FakeSteam::new(&apps());
    assert_eq!(succeed(&steam, &["history"]), "Nothing was changed yet.\n");

    succeed(&steam, &["unlock", "10", "LAMP"]);
    succeed(&steam, &["set-stat", "10", "Lamps", "7"]);
    succeed(&steam, &["reset", "10", "--achievements", "--yes"]);
    succeed(&steam, &["unlock", "20", "SAIL"]);
    // This changes nothing, so there is nothing to tell of it.
    succeed(&steam, &["unlock", "20", "SAIL"]);

    let printed = succeed(&steam, &["history", "10"]);
    // The times are of now, and everything else is known.
    let told: Vec<_> = printed
        .lines()
        .filter_map(|line| Some(line.split_once("  ")?.1))
        .map(|line| line.split(" (had been").next().unwrap())
        .collect();
    assert_eq!(
        told,
        [
            "Lantern Keep (10), reset",
            "locked LAMP  First light",
            "set Lamps  Lamps lit: 7 to 0",
            "set Depth  Depth: -1.5 to 0",
            "Lantern Keep (10), stored",
            "set Lamps  Lamps lit: 3 to 7",
            "Lantern Keep (10), stored",
            "unlocked LAMP  First light",
        ]
    );
    assert!(
        printed.contains("First light (had been unlocked 20"),
        "{printed}"
    );

    let all: serde_json::Value =
        serde_json::from_str(&succeed(&steam, &["history", "--json"])).unwrap();
    assert_eq!(all.as_array().unwrap().len(), 4);
    assert_eq!(all[0]["name"], "Tidebreaker");
}

#[test]
fn what_is_done_is_written_down_also_when_it_was_not_read_back() {
    let steam = FakeSteam::with_options(&apps(), &["leave-after-store"]);

    for change in [
        ["unlock", "10", "LAMP"].as_slice(),
        &["reset", "10", "--achievements", "--yes"],
    ] {
        assert!(fail(&steam, change).contains("this is done in Steam"));
    }

    let entries: serde_json::Value =
        serde_json::from_str(&succeed(&steam, &["history", "--json"])).unwrap();
    // The day that it had been unlocked is known to nobody else.
    assert_eq!(entries[0]["deed"], "reset");
    assert!(entries[0]["changes"][0]["locked"]["unlocked_at"].is_number());
    assert_eq!(entries[1]["changes"][0]["unlocked"]["id"], "LAMP");
}

#[test]
fn a_game_without_a_name_is_written_down_by_its_number() {
    // It belonged to the account only until then.
    let steam = FakeSteam::with_options(&apps(), &["take-away-after-store"]);
    fail(&steam, &["unlock", "10", "LAMP"]);

    let printed = succeed(&steam, &["history"]);
    assert!(printed.contains("  App 10 (10), stored\n"), "{printed}");
}

#[test]
fn lists_what_the_window_took_back() {
    let steam = FakeSteam::new(&apps());
    let data = program(&steam).with_file_name("samrr-data");
    fs::create_dir_all(&data).unwrap();
    fs::write(
        data.join("history.jsonl"),
        r#"{"at":0,"app_id":10,"name":"Lantern Keep","deed":"undone","changes":[]}"#,
    )
    .unwrap();

    let printed = succeed(&steam, &["history"]);

    assert!(
        printed.ends_with("  Lantern Keep (10), undone\n"),
        "{printed}"
    );
}

#[test]
fn a_change_that_cannot_be_written_down_is_still_made() {
    let steam = FakeSteam::new(&apps());
    let data = program(&steam).with_file_name("samrr-data");
    fs::create_dir_all(data.join("history.jsonl")).unwrap();

    let output = run(&steam, &["unlock", "10", "LAMP"]);

    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("The history could not be written"));
    assert!(succeed(&steam, &["show", "10"]).contains("[x] LAMP"));
}

#[test]
fn lists_games_in_the_order_that_is_asked_for() {
    let played = |id, name, minutes, last| {
        FakeApp::game(id, name)
            .with_achievement(FakeAchievement::new("A", "A", ""))
            .played(minutes, last)
    };
    let mut apps = [
        played(1, "Amber", 5, 30),
        played(2, "Bell", 50, 10),
        played(3, "Cobalt", 9, 20),
    ];
    apps[2].achievements[0].unlocked_at = Some(1);
    let steam = FakeSteam::new(&apps);

    for (order, first) in [
        ("name", "Amber"),
        ("last-played", "Amber"),
        ("played", "Bell"),
        ("progress", "Cobalt"),
    ] {
        let listed = succeed(&steam, &["games", "--sort", order]);
        assert!(
            listed.lines().next().unwrap().ends_with(first),
            "{order}: {listed}"
        );
    }
}

#[test]
fn says_how_many_players_have_an_achievement() {
    let steam = FakeSteam::new(&[FakeApp::game(10, "Lantern Keep")
        .with_achievement(FakeAchievement::new("LAMP", "First light", "Light a lamp").had_by(4.26))
        .with_achievement(FakeAchievement::new("NEW", "New", ""))]);

    let shown = succeed(&steam, &["show", "10"]);
    assert!(
        shown.contains("Light a lamp (4.3% of players)\n"),
        "{shown}"
    );
    assert!(shown.contains("NEW  New\n"), "{shown}");

    let table = succeed(&steam, &["show", "10", "--csv"]);
    assert!(
        table.contains("\nAchievement,LAMP,First light,Light a lamp,no,,4.3,"),
        "{table}"
    );
}
