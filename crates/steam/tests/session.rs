//! A session with the fake client, whose interfaces a C++ compiler laid out.
//!
//! Every test runs in a process of its own, as an app and a Steam are bound to one.

use std::time::{Duration, Instant};

use samrr_fake_steam::{
    FakeAchievement, FakeApp, FakeStat, FakeStatValue, FakeSteam, STATE_ENV, STEAM_ID, STORE_TIME,
    in_own_process,
};
use samrr_steam::{AchievementState, Session, SteamError, SteamId};

/// The app the tests run as.
const APP: u32 = 9_000_010;

/// How long an answer that comes is waited for.
const PATIENT: Duration = Duration::from_secs(5);

/// How long an answer that never comes is waited for.
const BRIEF: Duration = Duration::from_millis(50);

/// Longer than anything that is answered takes, and short enough to wait for.
const WAIT: Duration = Duration::from_secs(2);

/// The apps of the account: one that defines something, and one that is not owned.
fn apps() -> [FakeApp; 2] {
    [
        FakeApp::game(APP, "Lantern Keep")
            .with_achievement(FakeAchievement::new("ACH_LOCKED", "Locked", "").had_by(12.5))
            .with_achievement(FakeAchievement::new("ACH_UNLOCKED", "Unlocked", "").unlocked(12_345))
            .with_achievement(
                FakeAchievement::new("ACH_TIMELESS", "Timeless", "")
                    .unlocked(0)
                    .had_by(900.),
            )
            .with_stat(FakeStat::new("Games", "Games", FakeStatValue::Integer(-3)))
            .with_stat(FakeStat::new("Feet", "Feet", FakeStatValue::Float(1.25))),
        FakeApp::game(9_000_020, "Tidebreaker").not_owned(),
    ]
}

/// Run `body` with a session as `app`, against a client that misbehaves as `options` say.
fn with_session(test: &str, app: Option<u32>, options: &[&str], body: impl FnOnce(&Session)) {
    in_own_process(
        test,
        &FakeSteam::with_options(&apps(), options),
        app,
        |library| {
            body(&Session::connect(library).unwrap());
        },
    );
}

/// The error of connecting as `APP` to a client that misbehaves as `option` says.
fn refused(test: &str, option: &str, check: impl FnOnce(SteamError)) {
    in_own_process(
        test,
        &FakeSteam::with_options(&apps(), &[option]),
        Some(APP),
        |library| {
            check(Session::connect(library).unwrap_err());
        },
    );
}

#[test]
fn knows_the_account_and_the_app() {
    with_session("knows_the_account_and_the_app", Some(APP), &[], |session| {
        assert_eq!(session.app_id(), Some(APP));
        assert_eq!(session.steam_id(), SteamId(STEAM_ID));
        assert_eq!(
            session.steam_id().account_id(),
            samrr_fake_steam::ACCOUNT_ID
        );
        assert_eq!(session.steam_id().to_string(), STEAM_ID.to_string());
        assert_eq!(session.language(), "english");
        assert!(session.is_online());
    });
}

#[test]
fn tells_an_offline_client_and_another_language() {
    let test = "tells_an_offline_client_and_another_language";

    with_session(test, Some(APP), &["offline", "french"], |session| {
        assert!(!session.is_online());
        assert_eq!(session.language(), "french");
    });
}

#[test]
fn knows_what_is_owned_and_what_it_is_called_without_being_an_app() {
    let test = "knows_what_is_owned_and_what_it_is_called_without_being_an_app";

    with_session(test, None, &[], |session| {
        assert_eq!(session.app_id(), None);
        assert!(session.owns(APP));
        assert!(!session.owns(9_000_020));
        assert_eq!(
            session.app_data(APP, "name").as_deref(),
            Some("Lantern Keep")
        );
        assert_eq!(session.app_data(APP, "nothing"), None);
        assert_eq!(session.app_data(APP, "na\0me"), None);
        assert_eq!(session.app_data(1, "name"), None);
    });
}

#[test]
fn knows_no_achievement_before_they_are_received() {
    let test = "knows_no_achievement_before_they_are_received";

    with_session(test, Some(APP), &[], |session| {
        assert_eq!(session.achievement("ACH_UNLOCKED"), None);
        assert_eq!(session.integer("Games"), None);
    });
}

#[test]
fn reads_achievements_and_statistics() {
    with_session(
        "reads_achievements_and_statistics",
        Some(APP),
        &[],
        |session| {
            session.receive_stats(PATIENT).unwrap();

            let state = |unlocked, unlocked_at| {
                Some(AchievementState {
                    unlocked,
                    unlocked_at,
                })
            };

            assert_eq!(session.achievement("ACH_LOCKED"), state(false, None));
            assert_eq!(
                session.achievement("ACH_UNLOCKED"),
                state(true, Some(12_345))
            );
            assert_eq!(session.achievement("ACH_TIMELESS"), state(true, None));
            assert_eq!(session.achievement("ACH_MISSING"), None);

            // Asked for as the other kind, a statistic is not found. Were the two methods taken
            // for each other, these would be the wrong way around.
            assert_eq!(session.integer("Games"), Some(-3));
            assert_eq!(session.float("Games"), None);
            assert_eq!(session.float("Feet"), Some(1.25));
            assert_eq!(session.integer("Feet"), None);
        },
    );
}

#[test]
fn stores_what_was_changed() {
    with_session("stores_what_was_changed", Some(APP), &[], |session| {
        session.receive_stats(PATIENT).unwrap();

        session.set_achievement("ACH_LOCKED", true).unwrap();
        session.set_achievement("ACH_UNLOCKED", false).unwrap();
        session.set_integer("Games", 41).unwrap();
        session.set_float("Feet", -0.5).unwrap();
        session.store(PATIENT).unwrap();
        session.receive_stats(PATIENT).unwrap();

        assert_eq!(
            session.achievement("ACH_LOCKED"),
            Some(AchievementState {
                unlocked: true,
                unlocked_at: Some(STORE_TIME)
            }),
        );
        assert_eq!(
            session.achievement("ACH_UNLOCKED"),
            Some(AchievementState::default())
        );
        assert_eq!(session.integer("Games"), Some(41));
        assert_eq!(session.float("Feet"), Some(-0.5));
    });
}

#[test]
fn knows_its_answer_for_an_app_whose_number_does_not_fit_in_it() {
    const HIGH: u32 = 900_000_010;

    let steam = FakeSteam::new(&[FakeApp::game(HIGH, "High").with_stat(FakeStat::new(
        "Games",
        "Games",
        FakeStatValue::Integer(1),
    ))]);
    let test = "knows_its_answer_for_an_app_whose_number_does_not_fit_in_it";

    in_own_process(test, &steam, Some(HIGH), |library| {
        let session = Session::connect(library).unwrap();
        session.receive_stats(PATIENT).unwrap();

        assert_eq!(session.integer("Games"), Some(1));
    });
}

#[test]
fn what_is_not_stored_is_undone_by_asking_again() {
    let test = "what_is_not_stored_is_undone_by_asking_again";

    with_session(test, Some(APP), &[], |session| {
        session.receive_stats(PATIENT).unwrap();
        session.set_integer("Games", 41).unwrap();
        session.receive_stats(PATIENT).unwrap();

        assert_eq!(session.integer("Games"), Some(-3));
    });
}

#[test]
fn a_change_to_what_steam_does_not_know_is_refused() {
    let test = "a_change_to_what_steam_does_not_know_is_refused";

    with_session(test, Some(APP), &[], |session| {
        session.receive_stats(PATIENT).unwrap();

        let refused = |name: &str| {
            Err(SteamError::ChangeRefused {
                name: name.to_owned(),
            })
        };

        assert_eq!(
            session.set_achievement("ACH_MISSING", true),
            refused("ACH_MISSING")
        );
        assert_eq!(session.set_achievement("ACH\0", true), refused("ACH\0"));
        assert_eq!(session.set_integer("Feet", 1), refused("Feet"));
        assert_eq!(session.set_float("Games", 1.0), refused("Games"));
    });
}

#[test]
fn resets_the_statistics_and_leaves_the_achievements() {
    let test = "resets_the_statistics_and_leaves_the_achievements";

    with_session(test, Some(APP), &[], |session| {
        session.receive_stats(PATIENT).unwrap();
        session.reset(false, PATIENT).unwrap();

        assert_eq!(session.integer("Games"), Some(0));
        assert!(session.achievement("ACH_UNLOCKED").unwrap().unlocked);
    });
}

#[test]
fn resets_the_achievements_when_told_to() {
    with_session(
        "resets_the_achievements_when_told_to",
        Some(APP),
        &[],
        |session| {
            session.receive_stats(PATIENT).unwrap();
            session.reset(true, PATIENT).unwrap();

            assert_eq!(
                session.achievement("ACH_UNLOCKED"),
                Some(AchievementState::default())
            );
        },
    );
}

#[test]
fn says_when_the_app_is_not_owned() {
    with_session(
        "says_when_the_app_is_not_owned",
        Some(9_000_020),
        &[],
        |session| {
            assert_eq!(session.receive_stats(PATIENT), Err(SteamError::NoStats),);
        },
    );
}

#[test]
fn says_when_a_store_is_refused() {
    with_session(
        "says_when_a_store_is_refused",
        Some(APP),
        &["refuse-store"],
        |session| {
            session.receive_stats(PATIENT).unwrap();

            assert_eq!(session.store(PATIENT), Err(SteamError::StoreRefused));
            assert_eq!(session.reset(true, PATIENT), Err(SteamError::ResetRefused));
        },
    );
}

#[test]
fn says_when_a_value_goes_against_the_limits() {
    let test = "says_when_a_value_goes_against_the_limits";

    with_session(test, Some(APP), &["reject-store"], |session| {
        session.receive_stats(PATIENT).unwrap();
        session.set_integer("Games", 1_000).unwrap();

        assert_eq!(session.store(PATIENT), Err(SteamError::StoreRejected));
        assert_eq!(session.integer("Games"), Some(-3));
    });
}

#[test]
fn does_not_wait_for_ever() {
    with_session(
        "does_not_wait_for_ever",
        Some(APP),
        &["silent"],
        |session| {
            assert_eq!(
                session.receive_stats(BRIEF),
                Err(SteamError::TimedOut { waited: BRIEF })
            );
        },
    );
}

#[test]
fn says_when_steam_is_not_running() {
    refused("says_when_steam_is_not_running", "no-pipe", |error| {
        assert_eq!(error, SteamError::NotRunning);
    });
}

#[test]
fn says_when_nobody_is_signed_in() {
    refused("says_when_nobody_is_signed_in", "no-user", |error| {
        assert_eq!(error, SteamError::NotRunning);
    });
}

#[test]
fn says_when_steam_takes_it_for_another_app() {
    refused(
        "says_when_steam_takes_it_for_another_app",
        "wrong-app",
        |error| {
            assert_eq!(
                error,
                SteamError::AppMismatch {
                    expected: APP,
                    actual: 1
                }
            );
        },
    );
}

#[test]
fn says_when_the_client_lacks_an_interface() {
    refused(
        "says_when_the_client_lacks_an_interface",
        "old-client",
        |error| {
            assert_eq!(
                error,
                SteamError::MissingInterface {
                    interface: "STEAMUSERSTATS_INTERFACE_VERSION013".to_owned(),
                },
            );
        },
    );
}

#[test]
fn says_when_the_library_does_not_load() {
    let missing = std::path::Path::new("there/is/no/such/library");

    assert!(matches!(
        Session::connect(missing),
        Err(SteamError::Load { path, .. }) if path == missing,
    ));
}

#[test]
fn says_when_steam_does_not_even_take_the_question() {
    with_session(
        "says_when_steam_does_not_even_take_the_question",
        Some(APP),
        &["deaf"],
        |session| assert_eq!(session.receive_stats(PATIENT), Err(SteamError::NotRunning)),
    );
}

#[test]
fn says_when_steam_fails_to_store() {
    with_session(
        "says_when_steam_fails_to_store",
        Some(APP),
        &["fail-store"],
        |session| {
            session.receive_stats(PATIENT).unwrap();

            assert_eq!(
                session.store(PATIENT),
                Err(SteamError::StoreFailed { result: 2 })
            );
        },
    );
}

#[test]
fn takes_a_client_that_names_no_language_for_an_english_one() {
    with_session(
        "takes_a_client_that_names_no_language_for_an_english_one",
        None,
        &["no-language"],
        |session| assert_eq!(session.language(), "english"),
    );
}

#[test]
fn says_when_the_client_is_not_the_one_it_knows() {
    refused(
        "says_when_the_client_is_not_the_one_it_knows",
        "no-client",
        |error| {
            assert_eq!(
                error,
                SteamError::MissingInterface {
                    interface: "SteamClient018".to_owned(),
                },
            );
        },
    );
}

#[test]
fn says_when_the_client_cannot_say_which_app_it_is() {
    refused(
        "says_when_the_client_cannot_say_which_app_it_is",
        "no-utils",
        |error| {
            assert_eq!(
                error,
                SteamError::MissingInterface {
                    interface: "SteamUtils005".to_owned(),
                },
            );
        },
    );
}

#[test]
fn a_session_can_be_printed_without_looking_into_the_client() {
    with_session(
        "a_session_can_be_printed_without_looking_into_the_client",
        None,
        &[],
        |session| assert!(format!("{session:?}").contains("Interface(0x")),
    );
}

#[test]
fn waits_for_a_client_that_takes_its_time() {
    with_session(
        "waits_for_a_client_that_takes_its_time",
        Some(APP),
        &["slow"],
        |session| {
            assert_eq!(session.receive_stats(PATIENT), Ok(()));
            assert_eq!(session.store(PATIENT), Ok(()));
        },
    );
}

/// What the fake client is told, which it reads again with every connection.
fn tell_client(change: impl FnOnce(String) -> String) {
    let state = std::env::var_os(STATE_ENV).unwrap();
    let said = std::fs::read_to_string(&state).unwrap();

    std::fs::write(state, change(said)).unwrap();
}

#[test]
fn an_answer_to_an_earlier_question_is_not_taken_for_a_later_one() {
    in_own_process(
        "an_answer_to_an_earlier_question_is_not_taken_for_a_later_one",
        &FakeSteam::with_options(&apps(), &["slow"]),
        Some(APP),
        |library| {
            let session = Session::connect(library).unwrap();
            session.receive_stats(PATIENT).unwrap();
            assert_eq!(
                session.store(BRIEF),
                Err(SteamError::TimedOut { waited: BRIEF })
            );
            drop(session);

            // The answer comes once nobody waits for it any more, and says that all went well.
            std::thread::sleep(Duration::from_millis(500));
            tell_client(|said| format!("option\treject-store\n{said}"));

            let session = Session::connect(library).unwrap();
            assert_eq!(session.store(PATIENT), Err(SteamError::StoreRejected));
        },
    );
}

#[test]
fn lets_go_of_the_client_once_it_is_done() {
    in_own_process(
        "lets_go_of_the_client_once_it_is_done",
        &FakeSteam::with_options(&apps(), &["no-user"]),
        None,
        |library| {
            // With nobody signed in there is no user to let go of, and with somebody there is.
            assert!(Session::connect(library).is_err());
            tell_client(|said| said.replace("option\tno-user\n", ""));

            for _ in 0..2 {
                assert!(Session::connect(library).is_ok());
            }
        },
    );
}

/// Three achievements to ask about: one that so many players have, one of which nobody knows, and
/// one of which something is said that cannot be.
fn asked() -> [String; 3] {
    ["ACH_LOCKED", "ACH_UNLOCKED", "ACH_TIMELESS"].map(str::to_owned)
}

#[test]
fn knows_how_many_players_have_an_achievement() {
    let test = "knows_how_many_players_have_an_achievement";

    with_session(test, Some(APP), &[], |session| {
        session.receive_stats(PATIENT).unwrap();

        assert_eq!(
            session.percentages(&asked(), PATIENT),
            [Some(12.5), None, None],
        );
    });
}

/// What is said of some achievements in up to two seconds, and how long that took.
fn percentages_of(session: &Session, ids: &[String]) -> (Vec<Option<f32>>, Duration) {
    session.receive_stats(PATIENT).unwrap();
    let started = Instant::now();

    (session.percentages(ids, WAIT), started.elapsed())
}

#[test]
fn does_not_wait_once_steam_has_said_all_that_it_knows() {
    let test = "does_not_wait_once_steam_has_said_all_that_it_knows";

    with_session(test, Some(APP), &[], |session| {
        let (said, took) = percentages_of(session, &asked()[1..]);

        assert_eq!(said, [None, None]);
        assert!(took < WAIT, "{took:?}");
    });
}

#[test]
fn does_not_wait_when_steam_does_not_ask() {
    let test = "does_not_wait_when_steam_does_not_ask";

    with_session(test, Some(APP), &["no-percentages"], |session| {
        let (said, took) = percentages_of(session, &asked());

        assert_eq!(said, [None; 3]);
        assert!(took < WAIT, "{took:?}");
    });
}

#[test]
fn waits_for_an_answer_that_does_not_come_but_not_for_ever() {
    let test = "waits_for_an_answer_that_does_not_come_but_not_for_ever";

    with_session(test, Some(APP), &["silent-percentages"], |session| {
        let (said, took) = percentages_of(session, &asked());

        assert_eq!(said, [None; 3]);
        assert!(took >= WAIT, "{took:?}");
    });
}
