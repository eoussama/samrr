//! How a value is read as a text, a number or a yes or no, wherever it was written.

use samrr_keyvalues::{Entry, Section, Value};

#[test]
fn a_number_is_read_out_of_a_text_as_out_of_an_integer() {
    assert_eq!(Value::from("42").to_i32(), Some(42));
    assert_eq!(Value::from(" -7 ").to_i32(), Some(-7));
    assert_eq!(Value::from(42).to_i32(), Some(42));
    assert_eq!(Value::from(41.9_f32).to_i32(), Some(41));
    assert_eq!(Value::from(0x1_0000_0002_u64).to_i32(), Some(2));
    assert_eq!(Value::from(-3_i64).to_i32(), Some(-3));
}

#[test]
fn what_is_not_a_number_is_not_read_as_one() {
    assert_eq!(Value::from("many").to_i32(), None);
    assert_eq!(Value::from("1.5").to_i32(), None);
    assert_eq!(Value::Pointer(1).to_i32(), None);
    assert_eq!(Value::Color(1).to_f32(), None);
    assert_eq!(Value::from(Section::new()).to_i32(), None);
    assert_eq!(Value::from(Section::new()).to_bool(), None);
}

#[test]
fn a_float_is_read_out_of_a_text_as_out_of_a_number() {
    assert_eq!(Value::from("0.25").to_f32(), Some(0.25));
    assert_eq!(Value::from(3).to_f32(), Some(3.0));
    assert_eq!(Value::from(0.5_f32).to_f32(), Some(0.5));
    assert_eq!(Value::from(7_u64).to_f32(), Some(7.0));
    assert_eq!(Value::from(-7_i64).to_f32(), Some(-7.0));
}

#[test]
fn a_yes_is_any_number_but_zero() {
    assert_eq!(Value::from("1").to_bool(), Some(true));
    assert_eq!(Value::from("0").to_bool(), Some(false));
    assert_eq!(Value::from(-1).to_bool(), Some(true));
    assert_eq!(Value::from(0.9_f32).to_bool(), Some(false));
    assert_eq!(Value::from(0_u64).to_bool(), Some(false));
    assert_eq!(Value::from(-1_i64).to_bool(), Some(true));
    assert_eq!(Value::from(0_i64).to_bool(), Some(false));
    assert_eq!(Value::from("true").to_bool(), None);
}

#[test]
fn a_scalar_is_written_out_as_text_and_a_section_is_not() {
    assert_eq!(Value::from("as is").to_text().as_deref(), Some("as is"));
    assert_eq!(Value::from(-12).to_text().as_deref(), Some("-12"));
    assert_eq!(Value::from(1.5_f32).to_text().as_deref(), Some("1.5"));
    assert_eq!(Value::from(9_u64).to_text().as_deref(), Some("9"));
    assert_eq!(Value::from(-9_i64).to_text().as_deref(), Some("-9"));
    assert_eq!(Value::Pointer(8).to_text().as_deref(), Some("8"));
    assert_eq!(Value::Color(7).to_text().as_deref(), Some("7"));
    assert_eq!(Value::from(Section::new()).to_text(), None);
}

#[test]
fn only_a_text_is_borrowed_as_one() {
    assert_eq!(Value::from("text").as_str(), Some("text"));
    assert_eq!(Value::from(1).as_str(), None);
}

#[test]
fn a_path_is_walked_one_key_at_a_time() {
    let section = Section::new().with("a", Section::new().with("b", Section::new().with("c", 1)));

    assert_eq!(section.at(&["a", "b", "c"]), Some(&Value::Int32(1)));
    assert_eq!(section.at(&["A", "B", "C"]), Some(&Value::Int32(1)));
    assert_eq!(section.at(&["a", "missing", "c"]), None);
    assert_eq!(section.at(&["a", "b", "c", "past a scalar"]), None);
    assert_eq!(section.at(&[]), None);
    assert_eq!(
        section
            .get("a")
            .and_then(|a| a.get("b"))
            .and_then(|b| b.get("c")),
        section.at(&["a", "b", "c"])
    );
}

#[test]
fn a_section_is_built_and_walked_in_order() {
    let section: Section = [Entry::new("first", 1), Entry::new("second", "two")]
        .into_iter()
        .collect();

    let keys: Vec<_> = section
        .entries()
        .iter()
        .map(|entry| entry.key.as_str())
        .collect();
    let borrowed: Vec<_> = (&section)
        .into_iter()
        .map(|entry| entry.key.as_str())
        .collect();

    assert_eq!(keys, ["first", "second"]);
    assert_eq!(borrowed, keys);
    assert_eq!(section.section("first"), None);
    assert_eq!(section.into_iter().count(), 2);
}

#[test]
fn a_section_knows_whether_there_is_anything_in_it() {
    assert!(Section::new().is_empty());
    assert!(!Section::new().with("a", 1).is_empty());
}

#[test]
fn an_empty_text_counts_as_none() {
    let section = Section::new()
        .with("name", "Spacewar")
        .with("number", 480)
        .with("empty", "")
        .with("section", Section::new());

    assert_eq!(section.text("NAME").as_deref(), Some("Spacewar"));
    assert_eq!(section.text("number").as_deref(), Some("480"));

    for key in ["empty", "section", "missing"] {
        assert_eq!(section.text(key), None, "{key}");
    }
}
