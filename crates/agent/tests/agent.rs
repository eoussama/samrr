//! A conversation with an agent that talks to the fake Steam, from its start to its end.

use std::fs;
use std::process::Command;

use samrr_agent::{Agent, AgentError, AgentErrorKind};
use samrr_core::{AchievementChange, Changes, StatChange, StatRules, StatValue};
use samrr_fake_steam::{
    FakeAchievement, FakeApp, FakeStat, FakeStatValue, FakeSteam, STEAM_ID, STORE_TIME,
};

/// The game the tests are about.
const GAME: u32 = 9_000_010;

/// A game the account owns that defines nothing.
const EMPTY: u32 = 9_000_020;

/// A game the account does not own.
const FOREIGN: u32 = 9_000_030;

/// The apps of the tests.
fn apps() -> [FakeApp; 3] {
    [
        FakeApp::game(GAME, "Lantern Keep")
            .with_achievement(FakeAchievement::new(
                "LOCKED",
                "First light",
                "Light a lamp",
            ))
            .with_achievement(FakeAchievement::new("SECRET", "Secret", "Find it").hidden())
            .with_achievement(FakeAchievement::new("GUARDED", "Guarded", "").protected())
            .with_achievement(FakeAchievement::new("DONE", "Done", "").unlocked(12_345))
            .with_stat(
                FakeStat::new("Lamps", "Lamps lit", FakeStatValue::Integer(3))
                    .between(0, 100)
                    .increment_only(),
            )
            .with_stat(FakeStat::new(
                "Miles",
                "Miles walked",
                FakeStatValue::Float(1.5),
            )),
        FakeApp::game(EMPTY, "Tidebreaker"),
        FakeApp::game(FOREIGN, "Moss and Marrow").not_owned(),
    ]
}

/// Start an agent that finds `steam`, as `app_id`.
fn start(steam: &FakeSteam, app_id: Option<u32>) -> Result<Agent, AgentError> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_samrr-agent"));
    command.envs(steam.environment());

    Agent::start(command, app_id)
}

/// The kind of error that starting an agent on a client that misbehaves ends in.
fn start_kind(option: &str) -> AgentErrorKind {
    start(&FakeSteam::with_options(&apps(), &[option]), Some(GAME))
        .unwrap_err()
        .kind
}

/// To unlock or lock one achievement.
fn change(id: &str, unlocked: bool) -> Changes {
    Changes {
        achievements: vec![AchievementChange {
            id: id.to_owned(),
            unlocked,
        }],
        stats: Vec::new(),
    }
}

#[test]
fn says_whom_it_talks_to() {
    let steam = FakeSteam::new(&apps());

    let agent = start(&steam, None).unwrap();

    assert_eq!(agent.account().steam_id, STEAM_ID);
    assert_eq!(agent.account().language, "english");
    assert_eq!(agent.account().steam_root, steam.install().root());
    assert!(agent.account().online);
}

#[test]
fn gives_the_library_without_running_as_a_game() {
    let steam = FakeSteam::new(&apps());
    let mut agent = start(&steam, None).unwrap();

    let listing = agent.list_apps().unwrap();
    let names: Vec<_> = listing.apps.iter().map(|app| app.name.as_str()).collect();

    assert_eq!(names, ["Lantern Keep", "Tidebreaker"]);
    assert_eq!(listing.warning, None);
    assert_eq!(agent.describe_app(EMPTY).unwrap().name, "Tidebreaker");
    assert_eq!(
        agent.describe_app(FOREIGN).unwrap_err().kind,
        AgentErrorKind::NotOwned
    );
    assert_eq!(agent.load().unwrap_err().kind, AgentErrorKind::Other);
}

#[test]
fn gives_where_the_player_stands() {
    let steam = FakeSteam::new(&apps());
    let mut agent = start(&steam, Some(GAME)).unwrap();

    let game = agent.load().unwrap();
    let [locked, secret, guarded, done] = game.achievements.as_slice() else {
        panic!("four achievements, not {:?}", game.achievements);
    };

    assert_eq!(locked.name, "First light");
    assert_eq!(locked.description, "Light a lamp");
    assert_eq!(locked.icon.as_deref(), Some("locked.jpg"));
    assert_eq!(locked.icon_locked.as_deref(), Some("locked_locked.jpg"));
    assert!(!locked.unlocked && !locked.hidden && !locked.protected);
    assert!(secret.hidden);
    assert!(guarded.protected);
    assert!(done.unlocked);
    assert_eq!(done.unlocked_at, Some(12_345));

    assert_eq!(game.stats[0].value, StatValue::Integer(3));
    assert_eq!(
        game.stats[0].rules,
        StatRules {
            min: Some(StatValue::Integer(0)),
            max: Some(StatValue::Integer(100)),
            max_change: None,
            increment_only: true,
            protected: false,
        },
    );
    assert_eq!(game.stats[1].name, "Miles walked");
    assert_eq!(game.stats[1].value, StatValue::Float(1.5));
}

#[test]
fn stores_changes_that_the_next_agent_finds() {
    let steam = FakeSteam::new(&apps());
    let mut agent = start(&steam, Some(GAME)).unwrap();

    let stored = agent
        .store(Changes {
            achievements: vec![
                AchievementChange {
                    id: "LOCKED".to_owned(),
                    unlocked: true,
                },
                AchievementChange {
                    id: "DONE".to_owned(),
                    unlocked: false,
                },
            ],
            stats: vec![
                StatChange {
                    id: "Lamps".to_owned(),
                    value: StatValue::Integer(40),
                },
                StatChange {
                    id: "Miles".to_owned(),
                    value: StatValue::Float(2.25),
                },
            ],
        })
        .unwrap();

    assert_eq!(stored.achievements[0].unlocked_at, Some(STORE_TIME));
    assert!(!stored.achievements[3].unlocked);
    assert_eq!(stored.stats[0].value, StatValue::Integer(40));

    drop(agent);

    assert_eq!(start(&steam, Some(GAME)).unwrap().load().unwrap(), stored);
}

#[test]
fn stores_all_of_the_changes_or_none() {
    let steam = FakeSteam::new(&apps());
    let mut agent = start(&steam, Some(GAME)).unwrap();
    let before = agent.load().unwrap();

    let mut changes = change("LOCKED", true);
    changes.stats.push(StatChange {
        id: "Missing".to_owned(),
        value: StatValue::Integer(1),
    });

    let error = agent.store(changes).unwrap_err();

    assert_eq!(error.kind, AgentErrorKind::Refused);
    assert_eq!(error.to_string(), "Steam refused to change Missing");

    // The change that Steam did take must not slip in with a later one.
    let after = agent.store(change("SECRET", true)).unwrap();

    assert_eq!(after.achievements[0], before.achievements[0]);
    assert!(after.achievements[1].unlocked);
}

#[test]
fn says_when_steam_undoes_the_changes() {
    let steam = FakeSteam::with_options(&apps(), &["reject-store"]);
    let mut agent = start(&steam, Some(GAME)).unwrap();
    let before = agent.load().unwrap();

    assert_eq!(
        agent.store(change("LOCKED", true)).unwrap_err().kind,
        AgentErrorKind::Refused
    );
    assert_eq!(agent.load().unwrap(), before);
}

#[test]
fn resets_the_statistics_alone_or_with_the_achievements() {
    let steam = FakeSteam::new(&apps());
    let mut agent = start(&steam, Some(GAME)).unwrap();

    let stats_only = agent.reset(false).unwrap();

    assert_eq!(stats_only.stats[0].value, StatValue::Integer(0));
    assert_eq!(stats_only.unlocked_count(), 1);
    assert_eq!(agent.reset(true).unwrap().unlocked_count(), 0);
}

#[test]
fn tells_a_game_with_nothing_in_it_from_one_that_is_not_owned() {
    let steam = FakeSteam::new(&apps());
    let kind = |app_id| {
        start(&steam, Some(app_id))
            .unwrap()
            .load()
            .unwrap_err()
            .kind
    };

    assert_eq!(kind(EMPTY), AgentErrorKind::NothingToManage);
    assert_eq!(kind(FOREIGN), AgentErrorKind::NotOwned);

    fs::remove_file(steam.install().schema(GAME)).unwrap();
    assert_eq!(kind(GAME), AgentErrorKind::NothingToManage);
}

#[test]
fn passes_over_what_the_client_prints() {
    let steam = FakeSteam::with_options(&apps(), &["noisy"]);

    assert!(start(&steam, Some(GAME)).unwrap().load().is_ok());
}

#[test]
fn says_why_it_cannot_talk_to_steam() {
    assert_eq!(start_kind("no-pipe"), AgentErrorKind::NotRunning);
    assert_eq!(start_kind("no-user"), AgentErrorKind::NotRunning);
    assert_eq!(start_kind("old-client"), AgentErrorKind::Other);
    assert_eq!(start_kind("wrong-app"), AgentErrorKind::Other);
}

#[test]
fn says_when_there_is_no_steam() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_samrr-agent"));
    command
        .env("SAMRR_STEAM_ROOT", "there/is/no/such/folder")
        .env_remove("SAMRR_STEAM_CLIENT");

    let error = Agent::start(command, None).unwrap_err();

    assert_eq!(error.kind, AgentErrorKind::NotInstalled);
}

#[test]
fn says_when_the_program_is_not_an_agent() {
    let error = Agent::start(Command::new("there-is-no-such-program"), None).unwrap_err();

    assert_eq!(error.kind, AgentErrorKind::Other);
}
