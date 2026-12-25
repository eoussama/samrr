//! What ends up in the library, from which files, and how it is searched.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use samrr_fake_steam::{
    ACCOUNT_ID, AppInfoVersion, FakeAchievement, FakeApp, FakeSteam, app_info_file,
};
use samrr_keyvalues::{Section, Value, write_binary};
use samrr_library::{
    Account, App, AppFilter, AppInfoError, AppInfoFile, AppKind, AppList, Artwork, Library,
    achievement_icon_url, describe_app, filter_apps, list_apps, local_artwork,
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

        assert_eq!(
            file.app_ids().collect::<Vec<_>>(),
            [10, 20, 30, 40, 50, 60],
            "{version:?}"
        );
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
fn a_file_that_is_cut_short_gives_the_apps_before_the_cut() {
    let bytes = app_info_file(AppInfoVersion::V28, &apps()[..2]);

    let file = AppInfoFile::open(&bytes[..bytes.len() - 30]).unwrap();

    assert_eq!(file.app_ids().collect::<Vec<_>>(), [10]);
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

#[test]
fn passes_over_an_app_that_reads_badly() {
    let mut bytes = app_info_file(AppInfoVersion::V27, &[]);
    bytes.truncate(8);

    for (app_id, body) in [
        (1_u32, vec![0x7F]),
        (
            2,
            write_binary(&Section::new().with("appinfo", Section::new().with("appid", 2))),
        ),
    ] {
        bytes.extend(app_id.to_le_bytes());
        bytes.extend(u32::try_from(40 + body.len()).unwrap().to_le_bytes());
        bytes.extend([0; 40]);
        bytes.extend(body);
    }

    let file = AppInfoFile::open(&bytes).unwrap();

    assert_eq!(
        file.read_all(|_| true)
            .map(|(id, _)| id)
            .collect::<Vec<_>>(),
        [2]
    );
}

#[test]
fn searches_by_name_by_number_and_by_kind() {
    let app = |id, name: &str, kind| App {
        id,
        name: name.to_owned(),
        kind,
        artwork: Artwork::Url(String::new()),
    };
    let apps = [
        app(10, "Lantern Keep", AppKind::Game),
        app(20, "Tidebreaker 10", AppKind::Game),
        app(30, "Lantern Keep Demo", AppKind::Demo),
    ];

    let found = |query: &str, kinds: &[AppKind]| {
        filter_apps(
            &apps,
            &AppFilter {
                query: query.to_owned(),
                kinds: kinds.iter().copied().collect(),
            },
        )
    };

    assert_eq!(filter_apps(&apps, &AppFilter::default()), [0, 1]);
    assert_eq!(found("", &AppKind::ALL), [0, 1, 2]);
    assert_eq!(found(" LANTERN ", &AppKind::ALL), [0, 2]);
    assert_eq!(found("lantern", &[AppKind::Demo]), [2]);
    assert_eq!(found("10", &AppKind::ALL), [0, 1]);
    assert_eq!(found("nothing", &AppKind::ALL), [] as [usize; 0]);
    assert_eq!(AppFilter::default().kinds, HashSet::from([AppKind::Game]));
}

#[test]
fn knows_where_the_icon_of_an_achievement_is() {
    assert_eq!(
        achievement_icon_url(10, "won.jpg"),
        "https://cdn.steamstatic.com/steamcommunity/public/images/apps/10/won.jpg",
    );
}
