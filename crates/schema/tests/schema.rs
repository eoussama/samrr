//! What is read from a schema, in the newer and the older way of writing one.

use samrr_keyvalues::{ParseError, Section, Value, write_binary};
use samrr_schema::{
    GameSchema, Limits, Permission, SchemaError, StatKind, count_achievements, read_schema,
};

/// The bytes of a schema whose game holds `stats`.
fn schema(stats: Section) -> Vec<u8> {
    let game = Section::new()
        .with("gamename", "Spacewar")
        .with("stats", stats);

    write_binary(&Section::new().with("480", game))
}

/// What is read from a schema whose game holds `stats`, in `language`.
fn read_in(stats: Section, language: &str) -> GameSchema {
    read_schema(&schema(stats), 480, language).unwrap()
}

/// What is read from a schema whose game holds `stats`.
fn read(stats: Section) -> GameSchema {
    read_in(stats, "english")
}

/// A node that defines achievements, one for each of `bits`.
fn achievements(bits: impl IntoIterator<Item = Section>) -> Section {
    let mut section = Section::new();

    for (index, bit) in bits.into_iter().enumerate() {
        section.push(index.to_string(), bit);
    }

    Section::new()
        .with("type", "ACHIEVEMENTS")
        .with("type_int", 4)
        .with("bits", section)
}

#[test]
fn reads_an_achievement_whole() {
    let schema = read(
        Section::new().with(
            "1",
            achievements([Section::new()
                .with("name", "ACH_WIN_ONE_GAME")
                .with("bit", 0)
                .with("permission", "1")
                .with(
                    "display",
                    Section::new()
                        .with(
                            "name",
                            Section::new().with("english", "Winner").with("token", "#A"),
                        )
                        .with("desc", Section::new().with("english", "Win one game."))
                        .with("hidden", "1")
                        .with("icon", "won.jpg")
                        .with("icon_gray", "not_yet.jpg"),
                )]),
        ),
    );

    let [achievement] = schema.achievements.as_slice() else {
        panic!("one achievement is defined, not {:?}", schema.achievements);
    };

    assert_eq!(achievement.id, "ACH_WIN_ONE_GAME");
    assert_eq!(achievement.name, "Winner");
    assert_eq!(achievement.description, "Win one game.");
    assert!(achievement.hidden);
    assert_eq!(achievement.icon.as_deref(), Some("won.jpg"));
    assert_eq!(achievement.icon_locked.as_deref(), Some("not_yet.jpg"));
    assert_eq!(achievement.permission, Permission(1));
    assert!(achievement.is_protected());
}

#[test]
fn an_achievement_the_game_says_little_about_still_reads() {
    let schema = read(
        Section::new().with(
            "1",
            achievements([Section::new().with("name", "ACH_PLAIN").with(
                "display",
                Section::new()
                    .with("icon", "only.jpg")
                    .with("icon_gray", ""),
            )]),
        ),
    );

    let achievement = &schema.achievements[0];

    assert_eq!(achievement.name, "ACH_PLAIN");
    assert_eq!(achievement.description, "");
    assert!(!achievement.hidden);
    assert!(!achievement.is_protected());
    assert_eq!(achievement.icon_locked.as_deref(), Some("only.jpg"));
}

#[test]
fn a_text_is_read_in_the_language_asked_for_then_in_english() {
    let bit = |display| Section::new().with("name", "ACH").with("display", display);
    let both = Section::new()
        .with("english", "Winner")
        .with("french", "Gagnant");
    let english = Section::new().with("english", "Winner").with("french", "");
    let neither = Section::new().with("german", "Sieger");

    let name = |languages: Section| {
        let bits = achievements([bit(Section::new().with("name", languages))]);

        read_in(Section::new().with("1", bits), "french").achievements[0]
            .name
            .clone()
    };

    assert_eq!(name(both), "Gagnant");
    assert_eq!(name(english), "Winner");
    assert_eq!(name(neither), "ACH");
}

#[test]
fn a_text_may_be_given_once_for_every_language() {
    let bit = Section::new().with("name", "ACH").with(
        "display",
        Section::new()
            .with("name", "Winner")
            .with("desc", "#ACH_DESC"),
    );

    let schema = read_in(Section::new().with("1", achievements([bit])), "french");

    assert_eq!(schema.achievements[0].name, "Winner");
    assert_eq!(schema.achievements[0].description, "");
}

#[test]
fn reads_the_statistics_of_each_kind() {
    let schema = read(
        Section::new()
            .with(
                "1",
                Section::new()
                    .with("type", "INT")
                    .with("name", "NumGames")
                    .with("display", Section::new().with("name", "Games played"))
                    .with("min", "0")
                    .with("max", "100")
                    .with("maxchange", "5")
                    .with("default", "1")
                    .with("incrementonly", "1")
                    .with("permission", "2"),
            )
            .with(
                "2",
                Section::new()
                    .with("type", "FLOAT")
                    .with("name", "Feet")
                    .with("max", 1.5_f32),
            )
            .with(
                "3",
                Section::new().with("type", "AVGRATE").with("name", "Speed"),
            ),
    );

    let kinds: Vec<_> = schema.stats.iter().map(|stat| stat.kind).collect();
    let free = Limits {
        min: None,
        max: None,
        max_change: None,
    };

    assert_eq!(
        kinds,
        [
            StatKind::Integer(Limits {
                min: Some(0),
                max: Some(100),
                max_change: Some(5),
            }),
            StatKind::Float(Limits {
                max: Some(1.5),
                ..free
            }),
            StatKind::AverageRate(free),
        ],
    );
    assert_eq!(schema.stats[0].id, "NumGames");
    assert_eq!(schema.stats[0].name, "Games played");
    assert!(schema.stats[0].increment_only);
    assert!(schema.stats[0].is_protected());
    assert_eq!(schema.stats[1].name, "Feet");
    assert!(!schema.stats[1].increment_only);
    assert!(!schema.stats[1].is_protected());
}

#[test]
fn reads_the_older_way_of_giving_a_kind() {
    let node = |kind: Value| Section::new().with("type", kind).with("name", "Stat");

    let schema = read(
        Section::new()
            .with("1", node(Value::Int32(1)))
            .with("2", node("2".into()))
            .with("3", Section::new().with("type_int", 3).with("name", "Stat"))
            .with("4", node(Value::Int32(5)).with("bits", Section::new())),
    );

    assert!(matches!(
        schema
            .stats
            .iter()
            .map(|stat| stat.kind)
            .collect::<Vec<_>>()
            .as_slice(),
        [
            StatKind::Integer(_),
            StatKind::Float(_),
            StatKind::AverageRate(_)
        ],
    ));
    assert_eq!(schema.achievements.len(), 0);
}

#[test]
fn the_number_of_a_kind_makes_up_for_a_name_that_is_not_known() {
    let node = Section::new()
        .with("type", "WHOLE")
        .with("type_int", 1)
        .with("name", "Stat");

    assert!(matches!(
        read(Section::new().with("1", node)).stats[0].kind,
        StatKind::Integer(_)
    ));
}

#[test]
fn passes_over_what_has_no_id_and_what_is_of_no_known_kind() {
    let schema = read(
        Section::new()
            .with("1", Section::new().with("type", "INT"))
            .with("2", Section::new().with("type", "INT").with("name", ""))
            .with(
                "3",
                Section::new().with("type", "HOLOGRAM").with("name", "Stat"),
            )
            .with("4", Section::new().with("name", "Stat"))
            .with(
                "7",
                Section::new().with("type_int", 42).with("name", "Stat"),
            )
            .with("5", "not a node")
            .with(
                "6",
                achievements([Section::new(), Section::new().with("name", "ACH")]),
            ),
    );

    assert_eq!(schema.stats.len(), 0);
    assert_eq!(schema.achievements.len(), 1);
}

#[test]
fn a_limit_that_is_no_limit_is_left_out() {
    let node = Section::new()
        .with("type", "FLOAT")
        .with("name", "Feet")
        .with("min", f32::NEG_INFINITY)
        .with("max", "a lot")
        .with("maxchange", 0.0_f32)
        .with("default", f32::NAN);

    assert_eq!(
        read(Section::new().with("1", node)).stats[0].kind,
        StatKind::Float(Limits {
            min: None,
            max: None,
            max_change: None,
        }),
    );
}

#[test]
fn a_game_may_define_nothing() {
    let bytes = write_binary(&Section::new().with("480", Section::new().with("version", 1)));

    assert_eq!(
        read_schema(&bytes, 480, "english"),
        Ok(GameSchema::default())
    );
}

#[test]
fn refuses_a_damaged_schema_and_one_of_another_game() {
    let bytes = schema(Section::new());

    assert_eq!(
        read_schema(&bytes[..5], 480, "english"),
        Err(SchemaError::Damaged(ParseError::UnexpectedEnd {
            offset: 5
        })),
    );
    assert_eq!(
        read_schema(&bytes, 730, "english"),
        Err(SchemaError::MissingGame { app_id: 730 }),
    );
}

#[test]
fn a_permission_guards_an_achievement_more_than_a_statistic() {
    let guarded = |permission: i32| {
        let permission = Permission(permission);

        (
            permission.protects_achievement(),
            permission.protects_stat(),
        )
    };

    assert_eq!(guarded(0), (false, false));
    assert_eq!(guarded(1), (true, false));
    assert_eq!(guarded(2), (true, true));
    assert_eq!(guarded(4), (false, false));
}

#[test]
fn achievements_are_known_by_the_name_of_their_kind_or_by_its_number() {
    let bits = Section::new().with("0", Section::new().with("name", "ACH"));

    for (key, kind) in [
        ("type", Value::from("ACHIEVEMENTS")),
        ("type", Value::from("GroupAchievements")),
        ("type", Value::from("4")),
        ("type_int", Value::from(5)),
    ] {
        let node = Section::new()
            .with(key, kind.clone())
            .with("bits", bits.clone());
        let schema = read(Section::new().with("1", node));

        assert_eq!(schema.achievements.len(), 1, "{kind:?}");
    }
}

#[test]
fn a_name_that_starts_with_a_number_sign_is_a_name() {
    let read_name = |name: &str| {
        let display = Section::new().with("name", name);
        let bit = Section::new().with("name", "ACH").with("display", display);

        read(Section::new().with("1", achievements([bit]))).achievements[0]
            .name
            .clone()
    };

    assert_eq!(read_name("#1 Fan"), "#1 Fan");
    assert_eq!(read_name("#1"), "#1");
    assert_eq!(read_name("Winner #1"), "Winner #1");

    // One that was never filled in is told by the id.
    assert_eq!(read_name("#ACH_1_NAME"), "ACH");
}

#[test]
fn counts_the_achievements_that_are_unlocked() {
    let named = |bits: std::ops::Range<u32>| {
        let mut all = Section::new();
        for bit in bits {
            let name = format!("ACH_{bit}");
            all.push(bit.to_string(), Section::new().with("name", name.as_str()));
        }
        // One without an id is none.
        all.with("31", Section::new())
    };
    let run = |bits| Section::new().with("type", "4").with("bits", bits);
    let schema = schema(
        Section::new()
            .with("1", run(named(0..3)))
            .with(
                "2",
                run(named(0..2).with("31", Section::new().with("name", "LAST"))),
            )
            .with("3", run(named(0..4)))
            .with("4", Section::new().with("type", "1").with("name", "STEPS")),
    );
    let number = |data: i32| Section::new().with("data", data);
    let player = |cache: Section| write_binary(&Section::new().with("cache", cache));
    let count = |player: &[u8]| count_achievements(&schema, player, 480);

    // The last bit of a number is the one that makes it less than nothing. Nothing is said of the
    // third run, and the fourth is no run.
    let stands = Section::new()
        .with("crc", 7)
        .with("1", number(0b101))
        .with("2", number(i32::MIN | 0b10))
        .with("4", number(0b1111));
    assert_eq!(count(&player(stands)), Ok((4, 10)));
    assert_eq!(count(&player(Section::new())), Ok((0, 10)));

    assert!(count(b"\0cut").is_err());
    assert!(count_achievements(b"\0cut", &player(Section::new()), 480).is_err());
    let other = SchemaError::MissingGame { app_id: 481 };
    let none = count_achievements(&schema, &player(Section::new()), 481);
    assert_eq!(none, Err(other));
    let missing = SchemaError::MissingGame { app_id: 480 };
    assert_eq!(count(&write_binary(&Section::new())), Err(missing));
}
