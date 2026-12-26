//! What ends up in the library, from which files, and how it is searched.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use samrr_fake_steam::{
    ACCOUNT_ID, AppInfoVersion, FakeAchievement, FakeApp, FakeDetails, FakeSteam, app_info_file,
    app_info_parts, player_file, schema_file,
};
use samrr_keyvalues::{Section, Value, write_binary};
use samrr_library::{
    Account, Activity, App, AppFilter, AppInfoError, AppInfoFile, AppKind, AppList, AppOrder,
    Artwork, Details, Difference, Genre, Library, Progress, System, achievement_icon_url, app_name,
    describe_app, find_apps, list_apps, local_artwork,
};
use tempfile::tempdir;

/// An account that owns some apps, and knows the names of some.
struct FakeAccount {
    owned: Vec<u32>,
    names: Vec<(u32, &'static str)>,
}

impl Account for FakeAccount {
    fn owns(&self, app_id: u32) -> bool {
        self.owned.contains(&app_id)
    }

    fn app_data(&self, app_id: u32, key: &str) -> Option<String> {
        let (_, name) = self
            .names
            .iter()
            .find(|(id, _)| *id == app_id && key == "name")?;

        Some((*name).to_owned())
    }
}

/// An account that owns `owned`, and knows no names.
fn owner(owned: &[u32]) -> FakeAccount {
    FakeAccount {
        owned: owned.to_vec(),
        names: Vec::new(),
    }
}

/// The apps of the tests: one of each kind that matters.
fn apps() -> Vec<FakeApp> {
    vec![
        FakeApp::game(10, "tidebreaker").with_achievement(FakeAchievement::new("A", "A", "")),
        FakeApp::game(20, "Lantern Keep"),
        FakeApp::game(30, "Lantern Keep Demo").of_kind("Demo"),
        FakeApp::game(40, "Lantern Keep Soundtrack").of_kind("Music"),
        FakeApp::game(50, "Harbor Tools").of_kind("Tool"),
        FakeApp::game(60, "Somebody Else's"),
    ]
}

/// The library of `account` in `steam`.
fn library<'a>(steam: &'a FakeSteam, account: &'a FakeAccount) -> Library<'a, FakeAccount> {
    Library {
        install: steam.install(),
        account,
        account_id: ACCOUNT_ID,
        language: "english",
    }
}

/// The names of the apps in a list.
fn names(list: &AppList) -> Vec<&str> {
    list.apps.iter().map(|app| app.name.as_str()).collect()
}

/// Write a file, and the folders it is in.
fn write(path: &Path, contents: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

/// An app there is something to do in.
fn app(id: u32, name: &str, kind: AppKind) -> App {
    App {
        id,
        name: name.to_owned(),
        kind,
        artwork: Artwork::Url(String::new()),
        manageable: true,
        activity: Activity::default(),
        details: Arc::default(),
        told_apart_by: None,
    }
}

/// An app that was played.
fn played(id: u32, name: &str, minutes: u32, last: Option<u32>, progress: (u32, u32)) -> App {
    App {
        activity: Activity {
            minutes: Some(minutes),
            last_played: last,
            progress: Progress::new(progress.0, progress.1),
            progress_at: None,
        },
        ..app(id, name, AppKind::Game)
    }
}

/// The numbers of the apps a file describes.
fn app_ids(file: &AppInfoFile<'_>) -> Vec<u32> {
    file.read_all(|_| true).map(|(app_id, _)| app_id).collect()
}

#[test]
fn lists_what_is_owned_and_can_have_achievements_by_name() {
    let steam = FakeSteam::new(&apps());
    let account = owner(&[10, 20, 30, 40, 50]);

    let list = list_apps(&library(&steam, &account));

    assert_eq!(
        names(&list),
        [
            "Harbor Tools",
            "Lantern Keep",
            "Lantern Keep Demo",
            "tidebreaker"
        ]
    );
    assert_eq!(list.apps[0].kind, AppKind::Software);
    assert_eq!(list.apps[2].kind, AppKind::Demo);
    assert_eq!(list.incomplete, None);
}

#[test]
fn takes_the_name_the_client_gives_over_the_one_in_the_file() {
    let steam = FakeSteam::new(&apps());
    let account = FakeAccount {
        owned: vec![10],
        names: vec![(10, "Tidebreaker II")],
    };

    assert_eq!(
        names(&list_apps(&library(&steam, &account))),
        ["Tidebreaker II"]
    );
}

#[test]
fn adds_what_is_installed_or_was_played_when_the_client_does_not_describe_it() {
    let steam = FakeSteam::new(&apps());
    let account = FakeAccount {
        owned: vec![10, 70, 80],
        names: vec![(70, "Installed"), (80, "Played")],
    };

    write(
        &steam.install().library_folders(),
        r#""libraryfolders" { "0" { "path" "/games" "apps" { "70" "1" "10" "1" "90" "1" } } }"#,
    );
    write(
        &steam.install().local_config(ACCOUNT_ID),
        r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" { "80" { } "x" { } } } } } }"#,
    );

    assert_eq!(
        names(&list_apps(&library(&steam, &account))),
        ["Installed", "Played", "tidebreaker"],
    );
}

#[test]
fn says_when_the_list_may_be_incomplete() {
    let steam = FakeSteam::new(&apps());
    let account = FakeAccount {
        owned: vec![10],
        names: vec![(10, "Tidebreaker")],
    };
    let config =
        r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" { "10" { } } } } } }"#;

    write(&steam.install().local_config(ACCOUNT_ID), config);
    fs::remove_dir_all(steam.install().app_info_parts()).unwrap();
    write(&steam.install().app_info(), [1, 2, 3, 4, 0, 0, 0, 0]);

    let list = list_apps(&library(&steam, &account));

    assert_eq!(names(&list), ["Tidebreaker"]);
    assert_eq!(
        list.incomplete,
        Some(AppInfoError::UnknownFormat { magic: 0x0403_0201 })
    );

    fs::remove_file(steam.install().app_info()).unwrap();

    assert!(matches!(
        list_apps(&library(&steam, &account)).incomplete,
        Some(AppInfoError::Unreadable { .. }),
    ));
}

#[test]
fn lists_the_same_from_the_one_file_older_clients_write() {
    let steam = FakeSteam::new(&apps());
    let account = owner(&[10, 20, 30]);
    let library = library(&steam, &account);
    let split = list_apps(&library);

    fs::remove_dir_all(steam.install().app_info_parts()).unwrap();
    write(
        &steam.install().app_info(),
        app_info_file(AppInfoVersion::V29, &apps()),
    );

    assert_eq!(split.apps.len(), 3);
    assert_eq!(list_apps(&library), split);
    assert_eq!(describe_app(&library, 30).unwrap().kind, AppKind::Demo);
}

#[test]
fn a_damaged_file_leaves_the_others_be() {
    let steam = FakeSteam::new(&apps());
    let account = owner(&[10, 20, 30]);
    let (name, _) = app_info_parts(&apps()[..1]).remove(0);

    write(
        &steam.install().app_info_parts().join(name),
        [0x2A, 0x44, 0x56, 0x07, 1, 0, 0, 0],
    );

    let list = list_apps(&library(&steam, &account));

    assert_eq!(list.incomplete, Some(AppInfoError::Damaged));
    assert_eq!(list.apps.len(), 2);
}

#[test]
fn what_has_a_picture_is_found_when_nothing_describes_it() {
    let steam = FakeSteam::new(&apps());
    let account = FakeAccount {
        owned: vec![10, 20],
        names: vec![(10, "Tidebreaker"), (20, "Lantern Keep")],
    };
    let pictures = steam.install().library_cache();

    fs::remove_dir_all(steam.install().app_info_parts()).unwrap();
    write(&pictures.join("10/0a1b/library_header.jpg"), "");
    write(&pictures.join("20_header.jpg"), "");
    write(&pictures.join("60/header.jpg"), "");
    write(&pictures.join("assets.vdf"), "");

    let list = list_apps(&library(&steam, &account));

    assert_eq!(names(&list), ["Lantern Keep", "Tidebreaker"]);
    assert!(list.incomplete.is_some());
}

#[test]
fn tells_apps_of_the_same_name_apart() {
    let steam = FakeSteam::new(&[
        FakeApp::game(1, "Harbor").for_systems("windows"),
        FakeApp::game(2, "harbor").for_systems("macos"),
        FakeApp::game(3, "Quarry").for_systems("windows,linux"),
        FakeApp::game(4, "Quarry").for_systems("windows,linux"),
        FakeApp::game(5, "Quarry"),
        FakeApp::game(6, "Tide").for_systems("macos"),
    ]);
    let account = owner(&[1, 2, 3, 4, 5, 6]);
    let list = list_apps(&library(&steam, &account));

    let told: Vec<_> = list
        .apps
        .iter()
        .map(|app| (app.id, app.told_apart_by.clone()))
        .collect();

    assert_eq!(
        told,
        [
            (1, Some(Difference::Systems(vec![System::Windows]))),
            (2, Some(Difference::Systems(vec![System::Mac]))),
            (3, Some(Difference::Number)),
            (4, Some(Difference::Number)),
            (5, Some(Difference::Number)),
            // Nothing else has this name, so there is nothing to tell.
            (6, None),
        ],
    );
}

#[test]
fn takes_an_app_for_empty_only_when_steam_says_so() {
    let defined =
        FakeApp::game(3, "Defined").with_achievement(FakeAchievement::new("ONE", "One", ""));
    let steam = FakeSteam::new(&[
        FakeApp::game(1, "Marked").with_achievement(FakeAchievement::new("ONE", "One", "")),
        FakeApp::game(2, "Nothing in it"),
        // Neither is marked, and the client keeps what one of them defines.
        FakeApp::game(3, "Defined"),
        FakeApp::game(4, "Damaged"),
    ]);
    let account = FakeAccount {
        owned: vec![1, 2, 3, 4, 5],
        names: vec![(5, "Not described")],
    };
    let schema = |app_id| steam.install().schema(app_id);

    fs::remove_file(schema(1)).unwrap();
    write(&schema(3), schema_file(&defined));
    write(&schema(4), [1, 2, 3]);
    write(&steam.install().library_cache().join("5/header.jpg"), "");

    let list = list_apps(&library(&steam, &account));
    let empty: Vec<_> = list
        .apps
        .iter()
        .filter(|app| !app.manageable)
        .map(|app| app.id)
        .collect();

    assert_eq!(list.apps.len(), 5);
    assert_eq!(empty, [4, 2]);
}

#[test]
fn takes_an_app_without_a_name_for_empty_until_it_defines_something() {
    let steam = FakeSteam::new(&[]);
    write(&steam.install().app_info(), badly_written());
    let found = |names: &[(u32, &'static str)]| {
        let account = FakeAccount {
            owned: vec![20],
            names: names.to_vec(),
        };
        let app = list_apps(&library(&steam, &account)).apps.remove(0);

        (app.name, app.manageable)
    };

    // Steam says nothing about this one but its number.
    assert_eq!(found(&[]), ("App 20".to_owned(), false));
    assert_eq!(found(&[(20, "Named")]), ("Named".to_owned(), true));

    let defined = FakeApp::game(20, "").with_achievement(FakeAchievement::new("ONE", "One", ""));
    write(&steam.install().schema(20), schema_file(&defined));
    assert_eq!(found(&[]), ("App 20".to_owned(), true));
}

#[test]
fn describes_an_app_by_its_number_whatever_its_kind() {
    let steam = FakeSteam::new(&apps());
    let account = owner(&[20, 40, 70]);
    let library = library(&steam, &account);

    assert_eq!(describe_app(&library, 20).unwrap().name, "Lantern Keep");
    assert_eq!(describe_app(&library, 40).unwrap().id, 40);
    assert_eq!(describe_app(&library, 70).unwrap().name, "App 70");
    assert_eq!(describe_app(&library, 60), None);
}

#[test]
fn prefers_the_artwork_on_this_computer() {
    let steam = FakeSteam::new(&apps());
    let account = owner(&[20]);
    let kept = steam.install().library_cache().join("20/header.jpg");

    assert_eq!(
        describe_app(&library(&steam, &account), 20).unwrap().artwork,
        Artwork::Url(
            "https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/20/capsule_231x87.jpg"
                .to_owned(),
        ),
    );

    write(&kept, "");

    assert_eq!(
        describe_app(&library(&steam, &account), 20)
            .unwrap()
            .artwork,
        Artwork::File(kept),
    );
}

#[test]
fn finds_artwork_wherever_a_client_put_it() {
    let cache = tempdir().unwrap();
    let place = |relative: &str| {
        let path = cache.path().join(relative);
        write(&path, "");
        path
    };

    let beside = place("1_header.jpg");
    let within = place("2/header.jpg");
    let deeper = place("3/0a1b/library_header.jpg");
    place("3/library_600x900.jpg");

    assert_eq!(local_artwork(cache.path(), 1), Some(beside));
    assert_eq!(local_artwork(cache.path(), 2), Some(within));
    assert_eq!(local_artwork(cache.path(), 3), Some(deeper));
    assert_eq!(local_artwork(cache.path(), 4), None);
}

#[test]
fn reads_every_version_of_the_file() {
    for version in [
        AppInfoVersion::V27,
        AppInfoVersion::V28,
        AppInfoVersion::V29,
    ] {
        let bytes = app_info_file(version, &apps());
        let file = AppInfoFile::open(&bytes).unwrap();

        assert_eq!(app_ids(&file), [10, 20, 30, 40, 50, 60], "{version:?}");
        assert_eq!(
            file.read(30)
                .unwrap()
                .at(&["common", "type"])
                .and_then(Value::as_str),
            Some("Demo"),
            "{version:?}",
        );
        assert_eq!(file.read(70), None, "{version:?}");
    }
}

#[test]
fn reads_the_files_the_apps_are_split_over() {
    let parts = app_info_parts(&apps());
    let mut found: Vec<_> = parts
        .iter()
        .flat_map(|(_, bytes)| {
            let file = AppInfoFile::open(bytes).unwrap();

            file.read_all(|_| true)
                .map(|(app_id, info)| {
                    let info = info.unwrap();
                    let name = info.at(&["common", "name"]).and_then(Value::as_str);

                    (app_id, name.unwrap().to_owned())
                })
                .collect::<Vec<_>>()
        })
        .collect();
    found.sort();

    let all: Vec<_> = apps()
        .iter()
        .map(|app| (app.id, app.name.clone()))
        .collect();
    assert_eq!(found, all);

    // Most have no app in them when there are few.
    let empty: Vec<u8> = [0x0756_442A, 1, 7, 256, 0, 0, 0, 0, 0, 0, 0]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let empty = AppInfoFile::open(&empty).unwrap();
    assert_eq!(app_ids(&empty), [] as [u32; 0]);
    assert!(empty.is_whole());

    // Wherever one ends too soon, it is refused or gives no app, and never more than that.
    let (_, whole) = &parts[0];
    for end in 0..whole.len() - 1 {
        if let Ok(file) = AppInfoFile::open(&whole[..end]) {
            assert_eq!(app_ids(&file), [] as [u32; 0], "cut at {end}");
            assert!(!file.is_whole(), "cut at {end}");
        }
    }
}

#[test]
fn a_file_that_is_cut_short_gives_the_apps_before_the_cut() {
    let bytes = app_info_file(AppInfoVersion::V28, &apps()[..2]);

    assert!(AppInfoFile::open(&bytes).unwrap().is_whole());

    // Within the second app, and right before the number that says there are no more.
    for (end, apps) in [(30, vec![10]), (4, vec![10, 20])] {
        let file = AppInfoFile::open(&bytes[..bytes.len() - end]).unwrap();

        assert_eq!(app_ids(&file), apps);
        assert!(!file.is_whole());
    }
}

#[test]
fn refuses_a_file_whose_keys_are_missing() {
    let whole = app_info_file(AppInfoVersion::V29, &apps());
    let mut far = whole.clone();
    far[8..16].copy_from_slice(&u64::MAX.to_le_bytes());

    let damaged = |bytes: &[u8]| AppInfoFile::open(bytes).unwrap_err();

    assert_eq!(damaged(&whole[..whole.len() - 3]), AppInfoError::Damaged);
    assert_eq!(damaged(&far), AppInfoError::Damaged);
    assert_eq!(damaged(&whole[..6]), AppInfoError::Damaged);
}

/// A file that describes three apps, of which only the one in the middle can be read.
fn badly_written() -> Vec<u8> {
    let mut bytes = app_info_file(AppInfoVersion::V27, &[]);
    bytes.truncate(8);

    for (app_id, body) in [
        (10_u32, vec![0x7F]),
        (
            20,
            write_binary(&Section::new().with("appinfo", Section::new().with("appid", 20))),
        ),
        (
            30,
            write_binary(&Section::new().with("something else", Section::new())),
        ),
    ] {
        bytes.extend(app_id.to_le_bytes());
        bytes.extend(u32::try_from(40 + body.len()).unwrap().to_le_bytes());
        bytes.extend([0; 40]);
        bytes.extend(body);
    }

    bytes.extend(0_u32.to_le_bytes());
    bytes
}

#[test]
fn passes_over_an_app_that_reads_badly() {
    let bytes = badly_written();
    let file = AppInfoFile::open(&bytes).unwrap();

    let read: Vec<_> = file
        .read_all(|_| true)
        .map(|(id, info)| (id, info.is_some()))
        .collect();
    assert_eq!(read, [(10, false), (20, true), (30, false)]);
    assert!(file.is_whole());
}

#[test]
fn says_that_apps_may_be_missing_when_one_reads_badly() {
    let steam = FakeSteam::new(&[]);
    write(&steam.install().app_info(), badly_written());
    let listed = |owned: &[u32]| {
        let account = owner(owned);
        let list = list_apps(&library(&steam, &account));

        (list.apps.len(), list.incomplete)
    };

    assert_eq!(listed(&[10, 20]), (1, Some(AppInfoError::Damaged)));

    // One that is somebody else's is not missed.
    assert_eq!(listed(&[20]), (1, None));
}

#[test]
fn says_that_apps_may_be_missing_when_the_list_is_short() {
    let steam = FakeSteam::new(&apps());
    let account = owner(&[10, 20, 30, 50]);
    let part = fs::read_dir(steam.install().app_info_parts())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let mut bytes = fs::read(&part).unwrap();
    bytes.pop();
    fs::write(part, bytes).unwrap();

    let list = list_apps(&library(&steam, &account));

    assert_eq!(list.incomplete, Some(AppInfoError::Damaged));
}

#[test]
fn a_number_finds_its_app_whatever_is_shown() {
    let apps = [
        app(10, "Tidebreaker 10", AppKind::Demo),
        App {
            manageable: false,
            ..app(20, "Tidebreaker 20", AppKind::Software)
        },
        app(100, "Tidebreaker 100", AppKind::Demo),
    ];
    let look_for = |query: &str| {
        let filter = AppFilter {
            query: query.to_owned(),
            ..AppFilter::default()
        };

        find_apps(&apps, &filter).places
    };

    // The number of one is also in the name of another, which stays left out.
    assert_eq!(look_for("10"), [0]);
    assert_eq!(look_for("20"), [1]);
    assert_eq!(look_for("tidebreaker"), [] as [usize; 0]);
}

#[test]
fn searches_by_name_by_number_and_by_kind() {
    let apps = [
        app(10, "Lantern Keep", AppKind::Game),
        app(20, "Tidebreaker 10", AppKind::Game),
        app(30, "Lantern Keep Demo", AppKind::Demo),
        App {
            manageable: false,
            ..app(40, "Lantern Keep Test", AppKind::Game)
        },
    ];

    let found = |query: &str, kinds: &[AppKind]| {
        find_apps(
            &apps,
            &AppFilter {
                query: query.to_owned(),
                kinds: kinds.iter().copied().collect(),
                unmanageable: false,
                ..AppFilter::default()
            },
        )
        .places
    };

    assert_eq!(find_apps(&apps, &AppFilter::default()).places, [0, 1]);
    assert_eq!(found("", &AppKind::ALL), [0, 1, 2]);
    assert_eq!(found(" LANTERN ", &AppKind::ALL), [0, 2]);
    assert_eq!(found("lantern", &[AppKind::Demo]), [2]);
    assert_eq!(found("10", &AppKind::ALL), [0, 1]);
    assert_eq!(found("nothing", &AppKind::ALL), [] as [usize; 0]);
    assert_eq!(AppFilter::default().kinds, BTreeSet::from([AppKind::Game]));

    // What there is nothing to do in is shown only when it is asked for, whatever is searched.
    let with_all = |query: &str| {
        find_apps(
            &apps,
            &AppFilter {
                query: query.to_owned(),
                unmanageable: true,
                ..AppFilter::default()
            },
        )
        .places
    };
    assert_eq!(with_all(""), [0, 1, 3]);
    assert_eq!(with_all("test"), [3]);
    assert_eq!(found("test", &AppKind::ALL), [] as [usize; 0]);
}

#[test]
fn says_what_was_looked_for_and_is_not_shown() {
    let nothing_to_do = |id, name| App {
        manageable: false,
        ..app(id, name, AppKind::Game)
    };
    let apps = [
        app(10, "Lantern 10", AppKind::Game),
        nothing_to_do(20, "Lantern 20"),
        nothing_to_do(30, "Lantern 30"),
    ];
    let look_for = |query: &str, unmanageable| {
        let found = find_apps(
            &apps,
            &AppFilter {
                query: query.to_owned(),
                unmanageable,
                ..AppFilter::default()
            },
        );

        (found.unmanageable, found.unknown)
    };

    // The same number is left out and shown.
    assert_eq!(look_for("lantern", false), (2, None));
    assert_eq!(look_for("lantern", true), (2, None));
    assert_eq!(look_for(" 20 ", false), (1, None));

    assert_eq!(look_for("40", false), (0, Some(40)));
    assert_eq!(look_for("0", false), (2, None));
    assert_eq!(look_for("4x", false), (0, None));
}

#[test]
fn knows_where_the_icon_of_an_achievement_is() {
    assert_eq!(
        achievement_icon_url(10, "won.jpg"),
        "https://cdn.steamstatic.com/steamcommunity/public/images/apps/10/won.jpg",
    );
}

#[test]
fn knows_the_kinds_and_the_systems_steam_names() {
    let kind = AppKind::from_steam;

    assert_eq!(kind("Game"), Some(AppKind::Game));
    assert_eq!(kind("beta"), Some(AppKind::Game));
    assert_eq!(kind("DEMO"), Some(AppKind::Demo));
    assert_eq!(kind("mod"), Some(AppKind::Mod));
    assert_eq!(kind("Tool"), Some(AppKind::Software));
    assert_eq!(kind("application"), Some(AppKind::Software));
    assert_eq!(kind("music"), None);

    for (system, name) in [("windows", "Windows"), ("macos", "Mac"), ("linux", "Linux")] {
        assert_eq!(System::from_steam(system).unwrap().name(), name);
    }
    assert_eq!(System::from_steam("beos"), None);
}

#[test]
fn reads_the_old_list_too_while_it_is_there() {
    let steam = FakeSteam::new(&apps()[..1]);
    let account = owner(&[10, 20]);
    let renamed = FakeApp::game(10, "An older name");
    write(
        &steam.install().app_info(),
        app_info_file(AppInfoVersion::V29, &[renamed, apps()[1].clone()]),
    );

    let list = list_apps(&library(&steam, &account));

    // What the new one says comes first.
    assert_eq!(names(&list), ["Lantern Keep", "tidebreaker"]);
    assert_eq!(list.incomplete, None);
}

#[test]
fn says_what_was_played_and_how_much_of_it_is_unlocked() {
    let steam = FakeSteam::new(&[
        FakeApp::game(10, "Lantern Keep")
            .played(90, 1_700_000_000)
            .with_achievement(FakeAchievement::new("A", "A", "").unlocked(1))
            .with_achievement(FakeAchievement::new("B", "B", "")),
        FakeApp::game(20, "Never started").played(0, 0),
        FakeApp::game(30, "Unknown"),
        // This is what stands there when it was before anyone kept it.
        FakeApp::game(40, "Very old").played(600, 86_400),
    ]);
    let account = owner(&[10, 20, 30, 40]);

    let list = list_apps(&library(&steam, &account));

    let keep = list.apps[0].activity;
    assert_eq!(keep.minutes, Some(90));
    assert_eq!(keep.last_played, Some(1_700_000_000));
    assert_eq!(keep.progress, Progress::new(1, 2));
    assert_eq!(keep.progress_at, Some(1_700_000_000));
    // It has no achievements, of which none are unlocked.
    let never = list.apps[1].activity;
    assert_eq!((never.last_played, never.progress), (None, None));
    assert_eq!(list.apps[2].activity, Activity::default());
    let old = list.apps[3].activity;
    assert_eq!((old.minutes, old.last_played), (Some(600), None));

    let asked = describe_app(&library(&steam, &account), 10).unwrap();
    assert_eq!(asked.activity, keep);
}

#[test]
fn finds_the_progress_that_the_client_never_asked_its_servers_for() {
    let game =
        |unlocked: usize| {
            let ids = ["A", "B", "C"];
            let locked = ids.map(|id| FakeAchievement::new(id, id, ""));
            let achievements = locked.into_iter().enumerate().map(|(place, it)| {
                if place < unlocked { it.unlocked(1) } else { it }
            });

            achievements.fold(FakeApp::game(10, "Lantern Keep"), FakeApp::with_achievement)
        };
    let steam = FakeSteam::new(&[game(0)]);
    let install = steam.install();
    let account = owner(&[10]);
    let activity = || list_apps(&library(&steam, &account)).apps[0].activity;
    assert_eq!(activity(), Activity::default());

    // The page of the game in the library says it, among much else.
    let page = install.library_page(ACCOUNT_ID, 10);
    write(
        &page,
        r#"[["usernews", { "version": 1, "data": [] }], "what",
            ["workshop", { "data": { "nAchieved": 9, "nTotal": 9 } }],
            ["achievements", { "version": 2, "data": { "nAchieved": 1, "nTotal": 3, "vecHighlight": [] } }]]"#,
    );
    assert_eq!(activity().progress, Progress::new(1, 3));
    assert_eq!(activity().progress_at, None);

    // What the game stored here is surer, and it is known when that was.
    let stats = install.player_stats(ACCOUNT_ID, 10);
    write(&stats, player_file(&game(2)));
    assert_eq!(activity().progress, Progress::new(2, 3));
    let at = activity().progress_at.unwrap();
    assert!(at > 1_700_000_000);

    // What the servers said counts when it was said since then.
    let said = |time: u64| {
        write(
            &install.achievement_progress(ACCOUNT_ID),
            format!(
                r#"{{ "mapCache": [[10, {{ "unlocked": 3, "total": 3, "cache_time": {time} }}]] }}"#
            ),
        );
    };
    said(at - 1);
    assert_eq!(activity().progress, Progress::new(2, 3));
    said(at);
    assert_eq!(activity().progress, Progress::new(3, 3));

    // A damaged file says nothing.
    write(&install.achievement_progress(ACCOUNT_ID), "");
    write(&stats, "cut");
    assert_eq!(activity().progress, Progress::new(1, 3));
    write(&page, "[[");
    assert_eq!(activity().progress, None);
}

#[test]
fn takes_from_the_progress_what_it_understands() {
    let steam = FakeSteam::new(&[FakeApp::game(10, "Lantern Keep"), FakeApp::game(20, "Tide")]);
    let account = owner(&[10, 20]);
    let progress = steam.install().achievement_progress(ACCOUNT_ID);
    let progress_of = |place: usize| {
        let list = list_apps(&library(&steam, &account));

        list.apps[place].activity.progress
    };

    // Something a later client may write, and more unlocked than there are.
    write(
        &progress,
        r#"{ "nVersion": 9, "mapCache": [
            [10, { "unlocked": 9, "total": 4, "sets": [1], "cache_time": "noon" }],
            ["10", null], "what", [20, { "unlocked": -1, "total": 4 }]
        ] }"#,
    );
    assert_eq!(progress_of(0), Progress::new(4, 4));
    assert_eq!(progress_of(1), None);

    write(&progress, "{ broken");
    assert_eq!(progress_of(0), None);

    // Some have grown to many megabytes.
    write(
        &progress,
        format!(
            r#"{{ "mapCache": [[10, {{ "unlocked": 1, "total": 4 }}]] }}{}"#,
            " ".repeat(2 << 20)
        ),
    );
    assert_eq!(progress_of(0), Progress::new(1, 4));
}

#[test]
fn apps_are_in_the_order_that_is_asked_for() {
    let apps = [
        played(1, "Amber", 60, Some(300), (1, 3)),
        app(2, "Bell", AppKind::Game),
        played(3, "Cobalt", 600, Some(100), (2, 6)),
        played(4, "Dust", 5, None, (0, 9)),
        played(5, "Echoes", 5, Some(200), (7, 7)),
    ];
    let ordered = |order, pinned: &[u32]| -> Vec<u32> {
        let filter = AppFilter {
            order,
            pinned: pinned.iter().copied().collect(),
            ..AppFilter::default()
        };
        let places = find_apps(&apps, &filter).places;

        places.into_iter().map(|place| apps[place].id).collect()
    };

    assert_eq!(ordered(AppOrder::Name, &[]), [1, 2, 3, 4, 5]);
    assert_eq!(ordered(AppOrder::LastPlayed, &[]), [1, 5, 3, 2, 4]);
    assert_eq!(ordered(AppOrder::Played, &[]), [3, 1, 4, 5, 2]);
    assert_eq!(ordered(AppOrder::Progress, &[]), [5, 1, 3, 4, 2]);

    // Those that are pinned are in that order too, one that is not there takes no place.
    assert_eq!(ordered(AppOrder::Name, &[4, 2, 9]), [2, 4, 1, 3, 5]);
    assert_eq!(ordered(AppOrder::Played, &[1, 5]), [1, 5, 3, 4, 2]);
}

#[test]
fn tells_what_there_is_to_know_about_an_app() {
    let about = FakeDetails {
        developer: "Small House".to_owned(),
        publisher: "Big House".to_owned(),
        released: 1_600_000_000,
        // Work, which no game is, is left out.
        genres: vec![25, 53, 23],
        reviews: 92,
    };
    let steam = FakeSteam::new(&[
        FakeApp::game(10, "Lantern Keep")
            .for_systems("windows,macos,beos")
            .about(about),
        FakeApp::game(20, "Plain"),
        // One that is not out has no date, which is written as none after 1970.
        FakeApp::game(50, "Not out").about(FakeDetails {
            released: 0,
            reviews: 50,
            ..FakeDetails::default()
        }),
    ]);
    let account = owner(&[10, 20, 30, 50]);
    let details =
        |app_id| describe_app(&library(&steam, &account), app_id).map(|app| (*app.details).clone());

    assert_eq!(
        details(10),
        Some(Details {
            developers: vec!["Small House".to_owned()],
            publishers: vec!["Big House".to_owned()],
            released: Some(1_600_000_000),
            genres: vec![Genre::Adventure, Genre::Indie],
            systems: vec![System::Windows, System::Mac],
            reviews: Some(92),
        }),
    );
    // Of these nothing is known, and this one is somebody else's.
    assert_eq!(details(20), Some(Details::default()));
    assert_eq!(details(30), Some(Details::default()));
    assert_eq!(details(40), None);
    assert_eq!(details(50).unwrap().released, None);

    // Each app of the library has it with it.
    let list = list_apps(&library(&steam, &account));
    let app = list.apps.iter().find(|app| app.id == 10).unwrap();
    assert_eq!(app.details.reviews, Some(92));
}

#[test]
fn tells_what_an_app_is_called() {
    let steam = FakeSteam::new(&[FakeApp::game(20, "Tidebreaker")]);
    let account = FakeAccount {
        names: vec![(10, "Lantern Keep"), (30, "Somebody else's")],
        ..owner(&[10, 20, 40])
    };
    let name = |app_id| app_name(&library(&steam, &account), app_id);

    // Steam says so, or else its files do, and one without a name goes by its number.
    assert_eq!(name(10).as_deref(), Some("Lantern Keep"));
    assert_eq!(name(20).as_deref(), Some("Tidebreaker"));
    assert_eq!(name(40).as_deref(), Some("App 40"));
    assert_eq!(name(30), None);
}

#[test]
fn what_an_older_client_wrote_is_told_too() {
    let steam = FakeSteam::new(&[]);
    let account = owner(&[10]);
    let common = Section::new()
        .with("original_release_date", "900000000")
        .with("steam_release_date", "1600000000")
        .with("review_percentage", 0);
    let extended = Section::new()
        .with("developer", "Small House")
        .with("publisher", "");
    let info = Section::new().with(
        "appinfo",
        Section::new()
            .with("common", common)
            .with("extended", extended),
    );
    let body = [vec![0; 40], write_binary(&info)].concat();
    let length = u32::try_from(body.len()).unwrap();
    let header: Vec<_> = [0x0756_4427, 1, 10, length]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    write(
        &steam.install().app_info(),
        [header, body, vec![0; 4]].concat(),
    );

    let details = describe_app(&library(&steam, &account), 10)
        .unwrap()
        .details;

    assert_eq!(details.developers, ["Small House"]);
    assert_eq!(details.publishers, [""; 0]);
    assert_eq!(details.released, Some(900_000_000));
    // Nobody reviewed it, which is not that nobody likes it.
    assert_eq!(details.reviews, None);
}

#[test]
fn knows_the_genres_of_games() {
    assert_eq!((0..100).filter_map(Genre::from_steam).count(), 12);
    assert_eq!(Genre::from_steam(1), Some(Genre::Action));
}
