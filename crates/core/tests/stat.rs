//! Which values a statistic may be set to.

use samrr_core::{Stat, StatError, StatRules, StatValue, parse_stat};

use StatValue::{Float, Integer};

/// What setting a statistic that is at `value`, under `rules`, to `written` comes to.
fn set(value: StatValue, rules: StatRules, written: &str) -> Result<StatValue, StatError> {
    parse_stat(
        &Stat {
            id: String::new(),
            name: String::new(),
            value,
            rules,
        },
        written,
    )
}

#[test]
fn reads_a_number_of_the_kind_of_the_statistic() {
    let free = StatRules::default();

    assert_eq!(set(Integer(0), free, " -12 "), Ok(Integer(-12)));
    assert_eq!(set(Integer(0), free, "1.5"), Err(StatError::NotInteger));
    assert_eq!(
        set(Integer(0), free, "2147483648"),
        Err(StatError::NotInteger)
    );
    assert_eq!(set(Integer(0), free, ""), Err(StatError::NotInteger));
    assert_eq!(set(Float(0.0), free, "1.5"), Ok(Float(1.5)));
    assert_eq!(set(Float(0.0), free, "2"), Ok(Float(2.0)));
    assert_eq!(set(Float(0.0), free, "far"), Err(StatError::NotNumber));
    assert_eq!(set(Float(0.0), free, "inf"), Err(StatError::NotNumber));
    assert_eq!(set(Float(0.0), free, "NaN"), Err(StatError::NotNumber));
    assert_eq!(set(Float(0.0), free, "1e99"), Err(StatError::NotNumber));
}

#[test]
fn keeps_a_value_between_its_limits() {
    let rules = StatRules {
        min: Some(Integer(0)),
        max: Some(Integer(10)),
        ..StatRules::default()
    };

    assert_eq!(set(Integer(5), rules, "0"), Ok(Integer(0)));
    assert_eq!(set(Integer(5), rules, "10"), Ok(Integer(10)));
    assert_eq!(
        set(Integer(5), rules, "-1"),
        Err(StatError::TooLow { min: Integer(0) })
    );
    assert_eq!(
        set(Integer(5), rules, "11"),
        Err(StatError::TooHigh { max: Integer(10) })
    );
}

#[test]
fn lets_a_value_that_may_only_grow_only_grow() {
    let rules = StatRules {
        increment_only: true,
        ..StatRules::default()
    };

    assert_eq!(set(Float(5.0), rules, "5.5"), Ok(Float(5.5)));
    assert_eq!(
        set(Float(5.0), rules, "4.5"),
        Err(StatError::OnlyGrows { from: Float(5.0) })
    );
}

#[test]
fn keeps_a_change_within_how_far_one_may_go() {
    let rules = StatRules {
        max_change: Some(Integer(3)),
        ..StatRules::default()
    };
    let error = StatError::TooFar {
        max_change: Integer(3),
        from: Integer(5),
    };

    assert_eq!(set(Integer(5), rules, "8"), Ok(Integer(8)));
    assert_eq!(set(Integer(5), rules, "2"), Ok(Integer(2)));
    assert_eq!(set(Integer(5), rules, "9"), Err(error));
    assert_eq!(set(Integer(5), rules, "1"), Err(error));
}

#[test]
fn measures_the_longest_change_there_is() {
    let rules = StatRules {
        max_change: Some(Integer(i32::MAX)),
        ..StatRules::default()
    };

    assert!(matches!(
        set(Integer(i32::MIN), rules, "2147483647"),
        Err(StatError::TooFar { .. }),
    ));
}

#[test]
fn refuses_to_set_a_protected_statistic() {
    let rules = StatRules {
        protected: true,
        ..StatRules::default()
    };

    assert_eq!(set(Integer(5), rules, "6"), Err(StatError::Protected));
}

#[test]
fn always_lets_a_value_stay_where_it_is() {
    let rules = StatRules {
        min: Some(Integer(0)),
        max: Some(Integer(1)),
        protected: true,
        ..StatRules::default()
    };

    assert_eq!(set(Integer(5), rules, "5"), Ok(Integer(5)));
}

#[test]
fn says_what_is_wrong_in_words() {
    let said = |error: StatError| error.to_string();

    assert_eq!(
        said(StatError::TooHigh { max: Integer(10) }),
        "cannot be more than 10"
    );
    assert_eq!(
        said(StatError::OnlyGrows { from: Float(1.5) }),
        "can only grow from 1.5"
    );
    assert_eq!(
        said(StatError::TooFar {
            max_change: Integer(3),
            from: Integer(5)
        }),
        "can only change by 3 at a time from 5",
    );
}
