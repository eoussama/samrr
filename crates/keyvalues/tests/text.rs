//! The text form: what is read from it, and what is refused.

use samrr_keyvalues::{MAX_DEPTH, ParseError, Section, Value, read_text};

#[test]
fn reads_keys_texts_and_sections() {
    let text = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"/home/deck/.local/share/Steam"
		"apps"
		{
			"480"		"1024"
			"730"		"35184372088832"
		}
	}
}
"#;

    let section = read_text(text).unwrap();

    assert_eq!(
        section
            .at(&["libraryfolders", "0", "path"])
            .and_then(Value::as_str),
        Some("/home/deck/.local/share/Steam"),
    );
    assert_eq!(
        section
            .at(&["libraryfolders", "0", "apps"])
            .and_then(Value::as_section)
            .map(Section::len),
        Some(2),
    );
}

#[test]
fn reads_tokens_without_quotes() {
    let section = read_text("AppState { appid 480 name Spacewar }").unwrap();

    assert_eq!(
        section.at(&["AppState", "appid"]).and_then(Value::to_i32),
        Some(480)
    );
    assert_eq!(
        section.at(&["AppState", "name"]).and_then(Value::as_str),
        Some("Spacewar")
    );
}

#[test]
fn a_token_without_quotes_ends_at_a_quote_or_a_brace() {
    let section = read_text(r#"outer{inner"value"}"#).unwrap();

    assert_eq!(
        section.at(&["outer", "inner"]).and_then(Value::as_str),
        Some("value")
    );
}

#[test]
fn resolves_the_escapes_of_a_quoted_token() {
    let section = read_text(r#""path" "C:\\Program Files (x86)\\Steam" "say" "a \"b\"\tc\nd""#);
    let section = section.unwrap();

    assert_eq!(
        section.get("path").and_then(Value::as_str),
        Some(r"C:\Program Files (x86)\Steam"),
    );
    assert_eq!(
        section.get("say").and_then(Value::as_str),
        Some("a \"b\"\tc\nd")
    );
}

#[test]
fn keeps_a_backslash_that_escapes_nothing() {
    let section = read_text(r#""path" "D:\Games\Steam""#).unwrap();

    assert_eq!(
        section.get("path").and_then(Value::as_str),
        Some(r"D:\Games\Steam")
    );
}

#[test]
fn skips_comments_and_conditions() {
    let text = r#"
// The whole line is a comment.
"key" "value" // and so is the rest of this one
"windows" "yes" [$WIN32]
"url" "https://example.com/a//b"
"#;

    let section = read_text(text).unwrap();

    assert_eq!(section.len(), 3);
    assert_eq!(section.get("key").and_then(Value::as_str), Some("value"));
    assert_eq!(section.get("windows").and_then(Value::as_str), Some("yes"));
    assert_eq!(
        section.get("url").and_then(Value::as_str),
        Some("https://example.com/a//b")
    );
}

#[test]
fn a_single_slash_is_part_of_a_token() {
    let section = read_text("path /usr/lib").unwrap();

    assert_eq!(
        section.get("path").and_then(Value::as_str),
        Some("/usr/lib")
    );
}

#[test]
fn an_empty_text_is_an_empty_section() {
    assert!(read_text("").unwrap().is_empty());
    assert!(read_text("  \n\t// nothing here\n").unwrap().is_empty());
}

#[test]
fn keeps_a_key_written_twice() {
    let section = read_text(r#""tag" "a" "TAG" "b""#).unwrap();

    let all: Vec<_> = section.get_all("tag").filter_map(Value::as_str).collect();

    assert_eq!(all, ["a", "b"]);
    assert_eq!(section.get("Tag").and_then(Value::as_str), Some("a"));
}

#[test]
fn refuses_a_quote_that_never_ends() {
    assert_eq!(
        read_text("\"key\"\n\"value"),
        Err(ParseError::UnclosedQuote { line: 2 })
    );
    assert_eq!(
        read_text(r#""key" "value\"#),
        Err(ParseError::UnclosedQuote { line: 1 })
    );
}

#[test]
fn refuses_a_section_that_never_ends() {
    assert_eq!(
        read_text("a\n{\n b c\n"),
        Err(ParseError::UnclosedSection { line: 2 })
    );
}

#[test]
fn refuses_a_brace_that_closes_nothing() {
    assert_eq!(
        read_text("a b\n}"),
        Err(ParseError::UnexpectedClose { line: 2 })
    );
}

#[test]
fn refuses_a_key_without_a_value_and_a_section_without_a_key() {
    assert_eq!(
        read_text("lonely"),
        Err(ParseError::MissingValue { line: 1 })
    );
    assert_eq!(
        read_text("a { lonely }"),
        Err(ParseError::MissingValue { line: 1 })
    );
    assert_eq!(
        read_text("\n{ a b }"),
        Err(ParseError::MissingValue { line: 2 })
    );
}

#[test]
fn refuses_sections_nested_too_deep() {
    let text = "a {".repeat(MAX_DEPTH + 1);

    assert_eq!(
        read_text(&text),
        Err(ParseError::TooDeep { limit: MAX_DEPTH })
    );

    // As deep as it may be is not too deep.
    let deepest = "a {".repeat(MAX_DEPTH) + &"}".repeat(MAX_DEPTH);
    assert!(read_text(&deepest).is_ok());
}
