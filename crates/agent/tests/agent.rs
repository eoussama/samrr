//! A conversation with an agent that talks to the fake Steam, from its start to its end.

use std::fs;
use std::io::{BufRead as _, BufReader, Write as _};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::thread;
use std::time::Duration;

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
                    .by_at_most(50)
                    .increment_only(),
            )
            .with_stat(FakeStat::new(
                "Miles",
                "Miles walked",
                FakeStatValue::Float(1.5),
            ))
            .with_stat(FakeStat::new("Crowns", "Crowns", FakeStatValue::Integer(0)).protected()),
        FakeApp::game(EMPTY, "Tidebreaker"),
        FakeApp::game(FOREIGN, "Moss and Marrow").not_owned(),
    ]
}

/// The program of the tests, to be started as an agent.
fn agent_program() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_samrr-agent"));
    command.arg("--steam-agent");

    command
}

/// Start an agent that finds `steam`, as `app_id`.
fn start(steam: &FakeSteam, app_id: Option<u32>) -> Result<Agent, AgentError> {
    let mut command = agent_program();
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
fn says_what_it_talks_to() {
    let steam = FakeSteam::new(&apps());

    let agent = start(&steam, None).unwrap();

    assert_eq!(agent.account().steam_id, STEAM_ID);
    assert_eq!(agent.account().language, "english");
    assert!(agent.account().online);

    // What was decided about one account is not done to another.
    assert_eq!(agent.expect_account(STEAM_ID), Ok(()));
    let error = agent.expect_account(STEAM_ID + 1).unwrap_err();
    assert_eq!(error.kind, AgentErrorKind::OtherAccount);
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
    assert_eq!(agent.app_name(EMPTY).unwrap(), "Tidebreaker");
    assert_eq!(
        agent.app_name(FOREIGN).unwrap_err().kind,
        AgentErrorKind::NotOwned,
    );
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
            max_change: Some(StatValue::Integer(50)),
            increment_only: true,
            protected: false,
        },
    );
    assert_eq!(game.stats[1].name, "Miles walked");
    assert_eq!(game.stats[1].value, StatValue::Float(1.5));
    assert!(!game.stats[1].rules.protected);
    assert!(game.stats[2].rules.protected);
}

#[test]
fn asks_nobody_how_many_players_have_it_while_steam_is_offline() {
    let steam = FakeSteam::with_options(&apps(), &["offline"]);
    let mut agent = start(&steam, Some(GAME)).unwrap();
    let game = agent.load().unwrap();

    assert_eq!(agent.percentages(&game).unwrap(), [None; 4]);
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

    assert!(stored.taken_back.is_empty());
    let stored = stored.game.unwrap();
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
    let after = agent.store(change("SECRET", true)).unwrap().game.unwrap();

    assert_eq!(after.achievements[0], before.achievements[0]);
    assert!(after.achievements[1].unlocked);
}

#[test]
fn steam_takes_back_what_goes_against_the_limits_and_stores_the_rest() {
    let steam = FakeSteam::with_options(&apps(), &["reject-store"]);
    let mut agent = start(&steam, Some(GAME)).unwrap();
    let before = agent.load().unwrap();
    let mut changes = change("LOCKED", true);
    changes.stats.push(StatChange {
        id: "Lamps".to_owned(),
        value: StatValue::Integer(4),
    });

    let outcome = agent.store(changes.clone()).unwrap();
    let after = outcome.game.unwrap();

    assert!(after.achievements[0].unlocked);
    assert_eq!(after.stats, before.stats);
    assert_eq!(outcome.taken_back.achievements.len(), 0);
    assert_eq!(outcome.taken_back.stats, changes.stats);
}

#[test]
fn does_not_say_what_it_does_not_know_of_a_store() {
    let steam = FakeSteam::with_options(&apps(), &["reject-store", "leave-after-store"]);
    let mut agent = start(&steam, Some(GAME)).unwrap();
    let mut changes = change("LOCKED", true);
    changes.stats.push(StatChange {
        id: "Lamps".to_owned(),
        value: StatValue::Integer(4),
    });

    let outcome = agent.store(changes.clone()).unwrap();

    let error = outcome.game.unwrap_err();
    assert_eq!(error.kind, AgentErrorKind::Unanswered);
    assert!(error.message.contains("took back a part"), "{error}");
    // An achievement has no limits, and a statistic may have gone against its own.
    assert_eq!(outcome.taken_back.achievements, []);
    assert_eq!(outcome.taken_back.stats, changes.stats);
}

/// Whether the client of a Steam holds something that was changed and not stored, which it would
/// store by itself once the agent ends.
fn is_pending(steam: &FakeSteam) -> bool {
    steam.install().root().join("state.txt.pending").exists()
}

#[test]
fn nothing_that_failed_is_stored_later() {
    let steam = FakeSteam::with_options(&apps(), &["fail-store"]);
    let mut agent = start(&steam, Some(GAME)).unwrap();
    let before = agent.load().unwrap();

    let refused = agent.store(change("LOCKED", true)).unwrap_err();
    assert_eq!(refused.kind, AgentErrorKind::Refused);
    assert!(!is_pending(&steam));

    let refused = agent.reset(true).unwrap_err();
    assert_eq!(refused.kind, AgentErrorKind::Refused);
    assert!(!is_pending(&steam));
    assert_eq!(agent.load().unwrap(), before);
}

#[test]
fn resets_the_statistics_alone_or_with_the_achievements() {
    let steam = FakeSteam::new(&apps());
    let mut agent = start(&steam, Some(GAME)).unwrap();

    let stats_only = agent.reset(false).unwrap().game.unwrap();

    assert_eq!(stats_only.stats[0].value, StatValue::Integer(0));
    assert_eq!(stats_only.unlocked_count(), 1);
    let all = agent.reset(true).unwrap().game.unwrap();
    assert_eq!(all.unlocked_count(), 0);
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

    // Steam says the same of a game that is owned and has nothing to give.
    let steam = FakeSteam::with_options(&apps(), &["no-stats"]);
    let error = start(&steam, Some(GAME)).unwrap().load().unwrap_err();
    assert_eq!(error.kind, AgentErrorKind::NothingToManage);
}

#[test]
fn tells_a_schema_that_is_damaged_from_one_of_another_game() {
    let steam = FakeSteam::new(&apps());
    let schema = steam.install().schema(GAME);
    let kind = || start(&steam, Some(GAME)).unwrap().load().unwrap_err().kind;

    fs::copy(steam.install().schema(EMPTY), &schema).unwrap();
    assert_eq!(kind(), AgentErrorKind::NothingToManage);

    fs::write(schema, [1, 2, 3]).unwrap();
    assert_eq!(kind(), AgentErrorKind::Other);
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
    let mut command = agent_program();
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

/// An agent that is spoken to by hand, once it said that it is ready.
fn by_hand(steam: &FakeSteam) -> (Child, ChildStdin, BufReader<ChildStdout>) {
    let mut child = agent_program()
        .envs(steam.environment())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());

    let mut line = String::new();
    while !line.contains("ready") {
        line.clear();
        assert_ne!(output.read_line(&mut line).unwrap(), 0);
    }

    (child, input, output)
}

#[test]
fn an_agent_ends_with_whoever_started_it() {
    let (mut child, input, _output) = by_hand(&FakeSteam::new(&apps()));

    drop(input);

    assert!(child.wait().unwrap().success());
}

#[test]
fn an_agent_ends_when_it_is_asked_nonsense() {
    let (mut child, mut input, _output) = by_hand(&FakeSteam::new(&apps()));

    input
        .write_all(b"something the terminal printed\n@samrr what\n")
        .unwrap();

    assert!(child.wait().unwrap().success());
}

#[test]
fn an_agent_that_nobody_listens_to_says_that_it_failed() {
    let (mut child, mut input, output) = by_hand(&FakeSteam::new(&apps()));

    drop(output);

    // Another test that starts a program holds on to what is closed here for a moment, so the
    // first answer may still arrive somewhere.
    let ended = loop {
        if let Some(ended) = child.try_wait().unwrap() {
            break ended;
        }

        // Once the agent is gone, there is nobody to ask.
        let _ = input.write_all(b"@samrr \"list_apps\"\n");
        thread::sleep(Duration::from_millis(10));
    };

    assert!(!ended.success());
}

/// A program that answers what `said` says, line by line, whatever it is asked.
#[cfg(unix)]
fn pretender(steam: &FakeSteam, said: &str) -> Agent {
    let account = serde_json::to_string(start(steam, None).unwrap().account()).unwrap();
    let mut command = Command::new("sh");
    command.args([
        "-c",
        &format!("echo '@samrr {{\"ready\":{account}}}'; read -r _; {said}"),
    ]);

    Agent::start(command, None).unwrap()
}

#[cfg(unix)]
#[test]
fn says_when_an_agent_stops_working() {
    let steam = FakeSteam::new(&apps());

    for (said, reason) in [
        ("exit", "it ended without an answer"),
        (
            "echo '@samrr {\"apps\":{\"apps\":[],\"warning\":null}}'",
            "it answered something else than it was asked",
        ),
    ] {
        let error = pretender(&steam, said).load().unwrap_err();

        assert_eq!(error.kind, AgentErrorKind::Other);
        assert!(error.message.ends_with(reason), "{error}");
    }

    assert!(pretender(&steam, "exit").list_apps().is_err());
    assert!(
        pretender(&steam, "exit")
            .percentages(&start(&steam, Some(GAME)).unwrap().load().unwrap())
            .is_err()
    );
    // Nobody is asked about nothing.
    assert_eq!(
        pretender(&steam, "exit").percentages(&samrr_core::Game::default()),
        Ok(Vec::new()),
    );
    assert!(
        pretender(&steam, "echo '@samrr what'")
            .describe_app(GAME)
            .is_err()
    );
}

#[test]
fn a_game_with_one_side_is_worth_managing() {
    let achievements = FakeApp::game(GAME, "Lantern Keep")
        .with_achievement(FakeAchievement::new("ONE", "One", ""));
    let stats = FakeApp::game(EMPTY, "Tidebreaker").with_stat(FakeStat::new(
        "Lamps",
        "Lamps",
        FakeStatValue::Integer(1),
    ));
    let steam = FakeSteam::new(&[achievements, stats]);
    let load = |app_id| start(&steam, Some(app_id)).unwrap().load().unwrap();

    assert_eq!(load(GAME).achievements.len(), 1);
    assert_eq!(load(EMPTY).stats.len(), 1);
}

#[test]
fn asks_the_client_for_the_names_no_file_has() {
    let steam = FakeSteam::new(&apps());
    fs::remove_dir_all(steam.install().app_info_parts()).unwrap();
    let pictures = steam.install().library_cache();
    fs::create_dir_all(pictures.join(GAME.to_string())).unwrap();

    let listing = start(&steam, None).unwrap().list_apps().unwrap();

    assert_eq!(listing.apps.len(), 1);
    assert_eq!(listing.apps[0].name, "Lantern Keep");
    assert!(listing.warning.is_some());
}

/// How many programs this one started that it has not seen the end of.
#[cfg(target_os = "linux")]
fn children() -> usize {
    let own = std::process::id().to_string();

    // After its name in brackets, a program has its state and then the number of its parent.
    fs::read_dir("/proc")
        .unwrap()
        .filter_map(|entry| fs::read_to_string(entry.ok()?.path().join("stat")).ok())
        .filter(|stat| {
            stat.rsplit(')')
                .next()
                .and_then(|rest| rest.split_whitespace().nth(1))
                == Some(own.as_str())
        })
        .count()
}

// Steam takes an agent for a game that runs for as long as it is there.
#[cfg(target_os = "linux")]
#[test]
fn an_agent_is_gone_once_it_is_let_go_of() {
    let steam = FakeSteam::new(&apps());

    // The other tests have agents of their own, so this one counts where there are none.
    samrr_fake_steam::in_own_process(
        "an_agent_is_gone_once_it_is_let_go_of",
        &steam,
        None,
        |_| {
            let mut command = agent_program();
            command.stdin(Stdio::piped());
            let agent = Agent::start(command, None).unwrap();
            assert_eq!(children(), 1);

            drop(agent);
            assert_eq!(children(), 0);
        },
    );
}

#[test]
fn a_program_starts_itself_as_an_agent() {
    let steam = FakeSteam::new(&apps());
    let run = |argument: &str| {
        Command::new(env!("CARGO_BIN_EXE_samrr-agent"))
            .arg(argument)
            .envs(steam.environment())
            .stdin(Stdio::null())
            .output()
            .unwrap()
    };

    let talked = run("talk");
    assert!(talked.status.success());
    assert_eq!(String::from_utf8_lossy(&talked.stdout).trim(), "english");

    let refused = Command::new(env!("CARGO_BIN_EXE_samrr-agent"))
        .arg("talk")
        .envs(FakeSteam::with_options(&apps(), &["no-pipe"]).environment())
        .output()
        .unwrap();
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("Steam"));

    // It is one only when it is told to be.
    let neither = run("something else");
    assert!(!neither.status.success());
    assert_eq!(String::from_utf8_lossy(&neither.stdout), "");
}

#[test]
fn waits_for_a_schema_that_steam_still_writes() {
    let steam = FakeSteam::new(&apps());
    let schema = steam.install().schema(GAME);
    let whole = fs::read(&schema).unwrap();
    fs::remove_file(&schema).unwrap();
    let mut agent = start(&steam, Some(GAME)).unwrap();

    let writing = thread::spawn(move || {
        // It is there at first with only a part of what is to be in it.
        for length in [whole.len() / 2, whole.len()] {
            thread::sleep(Duration::from_millis(150));
            fs::write(&schema, &whole[..length]).unwrap();
        }
    });
    let game = agent.load().unwrap();
    writing.join().unwrap();

    assert_eq!(game.achievements.len(), 4);
}

#[test]
fn a_statistic_that_is_no_number_does_not_keep_the_others_away() {
    let stat = |id: &str, value| FakeStat::new(id, id, FakeStatValue::Float(value));
    let steam = FakeSteam::new(&[FakeApp::game(GAME, "Lantern Keep")
        .with_stat(stat("Speed", 1.5))
        .with_stat(stat("Rate", f32::NAN))
        .with_stat(stat("Peak", f32::INFINITY))]);

    let game = start(&steam, Some(GAME)).unwrap().load().unwrap();

    let ids: Vec<_> = game.stats.iter().map(|stat| stat.id.as_str()).collect();
    assert_eq!(ids, ["Speed"]);
}

#[test]
fn what_is_done_is_not_said_to_have_failed() {
    let steam = FakeSteam::with_options(&apps(), &["leave-after-store"]);

    let error = start(&steam, Some(GAME))
        .unwrap()
        .store(change("LOCKED", true))
        .unwrap()
        .game
        .unwrap_err();
    assert_eq!(error.kind, AgentErrorKind::Unread);
    assert!(error.message.contains("done in Steam"), "{error}");

    let mut next = start(&steam, Some(GAME)).unwrap();
    assert!(next.load().unwrap().achievements[0].unlocked);

    let error = next.reset(true).unwrap().game.unwrap_err();
    assert_eq!(error.kind, AgentErrorKind::Unread);
    let after = start(&steam, Some(GAME)).unwrap().load().unwrap();
    assert_eq!(after.unlocked_count(), 0);
}

#[test]
fn says_when_a_refused_change_may_have_left_others_behind() {
    let steam = FakeSteam::with_options(&apps(), &["leave-when-refused"]);
    let mut changes = change("LOCKED", true);
    changes.achievements.push(AchievementChange {
        id: "UNKNOWN".to_owned(),
        unlocked: true,
    });

    let error = start(&steam, Some(GAME))
        .unwrap()
        .store(changes)
        .unwrap_err();

    assert_eq!(error.kind, AgentErrorKind::Unanswered);
    assert!(error.message.contains("may still be stored"), "{error}");
}

#[test]
fn a_steam_that_cannot_say_is_not_one_with_nothing_to_say() {
    let steam = FakeSteam::with_options(&apps(), &["no-connection"]);

    let error = start(&steam, Some(GAME)).unwrap().load().unwrap_err();

    assert_eq!(error.kind, AgentErrorKind::Other);
    assert!(error.message.contains("result 3"), "{error}");
}

#[test]
fn an_agent_is_not_the_game_that_samrr_was_started_as() {
    let steam = FakeSteam::new(&apps());
    let from_steam = |app_id| {
        let mut command = agent_program();
        command
            .envs(steam.environment())
            .env("SteamAppId", "99")
            .env("SteamGameId", "99")
            .env("SteamOverlayGameId", "99");

        Agent::start(command, app_id).unwrap()
    };

    assert_eq!(from_steam(Some(GAME)).load().unwrap().achievements.len(), 4);
    assert_eq!(
        from_steam(None).load().unwrap_err().kind,
        AgentErrorKind::Other
    );
}

// The other systems do not let the file of a program go while it runs, or keep to its place.
#[cfg(target_os = "linux")]
#[test]
fn a_program_starts_itself_also_when_its_file_was_replaced() {
    let steam = FakeSteam::new(&apps());
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("samrr-agent");
    fs::hard_link(env!("CARGO_BIN_EXE_samrr-agent"), &program)
        .or_else(|_| fs::copy(env!("CARGO_BIN_EXE_samrr-agent"), &program).map(drop))
        .unwrap();

    let running = Command::new(&program)
        .arg("talk")
        .envs(steam.environment())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    fs::remove_file(&program).unwrap();
    fs::write(&program, "a newer one").unwrap();

    // Waiting for it lets go of its input first.
    let ran = running.wait_with_output().unwrap();
    assert!(ran.status.success());
    assert_eq!(String::from_utf8_lossy(&ran.stdout).trim(), "english");
}

#[test]
fn does_not_wait_for_a_frozen_steam_for_ever() {
    let [frozen, later] =
        ["frozen", "frozen-later"].map(|option| FakeSteam::with_options(&apps(), &[option]));
    let start = |steam: &FakeSteam| {
        let mut command = agent_program();
        command.envs(steam.environment()).env("SAMRR_PATIENCE", "1");

        Agent::start(command, Some(GAME))
    };

    let error = start(&frozen).unwrap_err();
    assert_eq!(error.kind, AgentErrorKind::Unanswered);
    assert!(error.message.contains("may be frozen"), "{error}");

    // It can freeze while nobody asks for anything, too, which the next question finds out.
    let mut agent = start(&later).unwrap();
    thread::sleep(Duration::from_millis(800));
    let error = agent.load().unwrap_err();
    assert!(error.kind.needs_a_new_agent(), "{error}");
}
