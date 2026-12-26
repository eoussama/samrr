//! Putting together the website, in every language.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{fs, io};

/// Where the website is put.
const FOLDER: &str = "dist/website";

/// Where the website is.
const ADDRESS: &str = "https://samrr.ouss.es";

/// The languages: how each is named to a browser, how it names itself, and which way it is written.
///
/// The first is what the others are translated from, and its pages are at the top. The others are
/// in a folder of their name.
const LANGUAGES: [(&str, &str, &str); 10] = [
    ("en", "English", "ltr"),
    ("ar", "العربية", "rtl"),
    ("de", "Deutsch", "ltr"),
    ("es", "Español", "ltr"),
    ("fr", "Français", "ltr"),
    ("it", "Italiano", "ltr"),
    ("ja", "日本語", "ltr"),
    ("ko", "한국어", "ltr"),
    ("zh-Hans", "简体中文", "ltr"),
    ("zh-Hant", "繁體中文", "ltr"),
];

/// Every page: its file, its title, and what it says it is about.
const PAGES: [(&str, &str, &str); 3] = [
    ("index.html", "{home.title}", "{home.description}"),
    (
        "disclaimer.html",
        "{footer.disclaimer} - Samrr",
        "{disclaimer.description}",
    ),
    (
        "privacy.html",
        "{footer.privacy} - Samrr",
        "{privacy.description}",
    ),
];

/// The page for an address there is nothing at. There is one for all of the website.
const MISSING: (&str, &str, &str) = (
    "404.html",
    "{missing.title} - Samrr",
    "{missing.description}",
);

/// Where the texts of the window are, one file for each language. The small Samrr on the first page
/// says what the real one does.
const WINDOW_TEXTS: &str = "apps/desktop/texts";

/// The texts of the window that change while the page is looked at. One about a number of things has
/// a form for each way to count them.
const WORDS: [&str; 28] = [
    "achievements.select",
    "achievements.selected",
    "after.locked",
    "after.unlocked",
    "ask.lose.end",
    "ask.lose.many",
    "ask.lose.this.date",
    "ask.store",
    "ask.store.go",
    "changes.dates",
    "changes.lock.loses",
    "changes.none",
    "changes.none.text",
    "changes.text",
    "changes.unstored",
    "done.stored",
    "done.undone",
    "locked",
    "now.unlocked",
    "progress",
    "rule.between",
    "statistics.will",
    "statistics.wrong",
    "store",
    "store.number",
    "undo.change",
    "unlock",
    "wrong.high",
];

/// The endings of the names of the texts about a number of things.
const FORMS: [&str; 5] = ["one", "two", "few", "many", "other"];

/// What the pages use, and what it is called there.
const FILES: [(&str, &str); 13] = [
    ("website/style.css", "style.css"),
    ("website/choices.js", "choices.js"),
    ("website/page.js", "page.js"),
    ("website/robots.txt", "robots.txt"),
    ("website/social.png", "social.png"),
    ("website/games.webp", "games.webp"),
    ("website/fonts/archivo.woff2", "archivo.woff2"),
    ("website/fonts/LICENSE", "archivo-license.txt"),
    ("assets/screenshots/light.webp", "light.webp"),
    ("assets/screenshots/dark.webp", "dark.webp"),
    ("assets/icons/32x32.png", "icon-32.png"),
    ("assets/icons/128x128.png", "icon-128.png"),
    ("assets/icons/256x256.png", "icon-256.png"),
];

/// Put the website together from the workspace in `root`, in `folder` or where it is looked for.
///
/// `version` is the one it offers to download, which is the last that was released. Gives the
/// folder it is in.
pub(crate) fn build(root: &Path, folder: Option<&Path>, version: &str) -> io::Result<PathBuf> {
    let folder = folder.map_or_else(|| root.join(FOLDER), Path::to_path_buf);
    let source = root.join("website");
    let layout = fs::read_to_string(source.join("layout.html"))?;
    let mut map = String::new();

    for (language, _, direction) in LANGUAGES {
        let texts = fs::read_to_string(source.join(format!("texts/{language}.txt")))?;
        let window = fs::read_to_string(root.join(format!("{WINDOW_TEXTS}/{language}.txt")))?;
        let window: BTreeMap<_, _> = read_texts(&window).collect();
        let home = home(language);
        let missing = (language == LANGUAGES[0].0).then_some(MISSING);

        fs::create_dir_all(folder.join(&home[1..]))?;

        for (name, title, description) in PAGES.into_iter().chain(missing) {
            let content = fs::read_to_string(source.join("pages").join(name))?;
            let mut page = layout
                .replace("{title}", title)
                .replace("{description}", description)
                .replace("{content}", content.trim_end())
                .replace("{languages}", &choices(language, name))
                .replace("{alternates}", &alternates(name));

            for (key, text) in read_texts(&texts) {
                page = page.replace(&format!("{{{key}}}"), text);
            }

            let page = say_as_the_window(&page, &window)
                .replace("{language}", language)
                .replace("{direction}", direction)
                .replace("{home}", &home)
                .replace("{files}", &files(version))
                .replace("{version}", version)
                .replace("{words}", &words(&window)?);

            fs::write(folder.join(&home[1..]).join(name), page)?;

            if name != MISSING.0 {
                let _ = writeln!(map, "{ADDRESS}{}", address(language, name));
            }
        }
    }

    fs::write(folder.join("sitemap.txt"), map)?;

    for (from, to) in FILES {
        fs::copy(root.join(from), folder.join(to))?;
    }

    Ok(folder)
}

/// Put the texts of the window where a page asks for one, as `{app.store}` does. What goes into it
/// is said with it: `{app.ask.store|number=1|game=Lantern Keep}`.
fn say_as_the_window(page: &str, texts: &BTreeMap<&str, &str>) -> String {
    let mut parts = page.split("{app.");
    let mut filled = parts.next().unwrap_or_default().to_owned();

    for (asked, rest) in parts.filter_map(|part| part.split_once('}')) {
        let mut asked = asked.split('|');
        let name = asked.next().unwrap_or_default();
        // About a number of things there is one here at most, which not every language tells apart.
        let text = ["", ".one", ".other"]
            .into_iter()
            .find_map(|form| texts.get(format!("{name}{form}").as_str()))
            .copied()
            .unwrap_or("{missing}");
        let text = asked.filter_map(|value| value.split_once('=')).fold(
            text.to_owned(),
            |text, (name, value)| {
                text.replace(&format!("{{{name}}}"), &format!("<bdi>{value}</bdi>"))
            },
        );

        filled += &text;
        filled += rest;
    }

    filled
}

/// The texts in [`WORDS`] by their names, for the page to read.
fn words(texts: &BTreeMap<&str, &str>) -> io::Result<String> {
    let is_wanted = |name: &str| {
        let (word, form) = name.rsplit_once('.').unwrap_or((name, ""));

        WORDS.contains(&name) || FORMS.contains(&form) && WORDS.contains(&word)
    };
    let words: BTreeMap<_, _> = texts.iter().filter(|(name, _)| is_wanted(name)).collect();

    Ok(serde_json::to_string(&words)?)
}

/// Where the pages of a language are.
fn home(language: &str) -> String {
    if language == LANGUAGES[0].0 {
        "/".to_owned()
    } else {
        format!("/{language}/")
    }
}

/// Where a page is in a language. There is only the first one for what has no page.
fn address(language: &str, name: &str) -> String {
    let home = home(language);

    if name == PAGES[0].0 || name == MISSING.0 {
        home
    } else {
        format!("{home}{name}")
    }
}

/// How the address of every file of a release begins.
fn files(version: &str) -> String {
    format!("https://github.com/eoussama/samrr/releases/download/v{version}/samrr-{version}")
}

/// The languages to choose from on a page, with the one it is in chosen.
fn choices(chosen: &str, name: &str) -> String {
    let choice = |(language, own_name, _): (&str, &str, &str)| {
        let mark = if language == chosen { " selected" } else { "" };
        let address = address(language, name);

        format!(
            "            <option value=\"{address}\" lang=\"{language}\"{mark}>{own_name}</option>"
        )
    };

    LANGUAGES.map(choice).join("\n")
}

/// Where a page is in every language, for a browser and for what searches the web.
fn alternates(name: &str) -> String {
    let link = |language: &str, address: String| {
        format!("    <link rel=\"alternate\" hreflang=\"{language}\" href=\"{ADDRESS}{address}\">")
    };
    let any = link("x-default", address(LANGUAGES[0].0, name));

    LANGUAGES
        .map(|(language, _, _)| link(language, address(language, name)))
        .into_iter()
        .chain([any])
        .collect::<Vec<_>>()
        .join("\n")
}

/// The texts of a language by their names, from what its file says.
fn read_texts(file: &str) -> impl Iterator<Item = (&str, &str)> {
    file.lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once(" = "))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use tempfile::{TempDir, tempdir};

    use super::*;

    /// The folder of the workspace.
    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
    }

    /// The website, put together for a version that never was.
    fn built() -> TempDir {
        let folder = tempdir().unwrap();
        build(root(), Some(folder.path()), "1.2.3").unwrap();

        folder
    }

    /// The path of every page, in every language.
    fn pages() -> Vec<String> {
        LANGUAGES
            .iter()
            .flat_map(|(language, _, _)| {
                PAGES.map(|(name, _, _)| format!("{}{name}", home(language)))
            })
            .chain([format!("/{}", MISSING.0)])
            .collect()
    }

    /// The values that a page gives one of the properties in it, as `href` is one.
    fn values<'a>(page: &'a str, property: &str) -> Vec<&'a str> {
        page.split(&format!(" {property}=\""))
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect()
    }

    #[test]
    fn every_page_is_whole_and_leads_somewhere() {
        let folder = built();
        let read = |path: &str| fs::read(folder.path().join(&path[1..]));

        for name in pages() {
            let page = String::from_utf8(read(&name).unwrap()).unwrap();
            let written = page
                .split_once("id=\"words\">")
                .and_then(|(before, rest)| Some((before, rest.split_once("</script>")?)))
                .map_or(page.clone(), |(before, (_, after))| {
                    format!("{before}{after}")
                });
            assert!(
                !written.contains('{'),
                "{name} has something left to fill in"
            );

            // Who made it and where to write to are linked wherever they stand.
            for (text, address) in [
                ("Oussama Essamadi", "https://ouss.es"),
                ("hi@ouss.es", "https://to.ouss.es/mail"),
            ] {
                let link = format!("<a href=\"{address}\">{text}</a>");

                assert_eq!(
                    page.matches(text).count(),
                    page.matches(&link).count(),
                    "{name}: {text}",
                );
            }

            // Where there is a short link, it is the one that is used.
            for (address, short) in [
                ("https://github.com/eoussama/samrr", "samrr/source"),
                ("https://github.com/eoussama/samrr/issues", "samrr/support"),
                (
                    "https://github.com/eoussama/samrr/releases/latest",
                    "samrr/download",
                ),
                ("https://github.com/sponsors/eoussama", "sponsor"),
            ] {
                assert!(
                    !values(&page, "href").contains(&address),
                    "{name}: https://to.ouss.es/{short} leads there",
                );
            }

            // What every page has to lead to.
            let links = values(&page, "href");
            for wanted in ["disclaimer.html", "privacy.html", "https://to.ouss.es/tip"] {
                assert!(
                    links.iter().any(|link| link.ends_with(wanted)),
                    "{name}: {wanted}",
                );
            }

            let own = links
                .iter()
                .map(|link| link.trim_start_matches(ADDRESS))
                .chain(values(&page, "src"))
                .chain(values(&page, "value"))
                .filter(|link| link.starts_with('/') || link.starts_with('#'));
            for link in own {
                let (path, place) = link.split_once('#').unwrap_or((link, ""));
                let target = match path {
                    "" => page.clone(),
                    path => {
                        let index = if path.ends_with('/') {
                            "index.html"
                        } else {
                            ""
                        };
                        let target = read(&format!("{path}{index}"));
                        assert!(target.is_ok(), "{name} leads to {link}, which is not there");

                        String::from_utf8_lossy(&target.unwrap()).into_owned()
                    }
                };

                assert!(
                    place.is_empty() || target.contains(&format!("id=\"{place}\"")),
                    "{name} leads to {link}, which has no such place",
                );
            }

            // Nothing comes from anywhere else, as the privacy policy says.
            for source in values(&page, "src") {
                assert!(source.starts_with('/'), "{name} loads {source}");
            }
        }
    }

    #[test]
    fn every_page_leads_to_itself_in_the_other_languages() {
        let folder = built();
        let page = |path: &str| fs::read_to_string(folder.path().join(path)).unwrap();

        let german = page("de/privacy.html");
        assert_eq!(german.matches("<option value=\"/").count(), LANGUAGES.len(),);
        assert!(
            german.contains(
                "<option value=\"/de/privacy.html\" lang=\"de\" selected>Deutsch</option>"
            )
        );
        assert!(german.contains("<option value=\"/privacy.html\" lang=\"en\">English</option>"));
        assert_eq!(german.matches(" selected>").count(), 1);

        for (language, address) in [
            ("en", "https://samrr.ouss.es/privacy.html"),
            ("ar", "https://samrr.ouss.es/ar/privacy.html"),
            ("x-default", "https://samrr.ouss.es/privacy.html"),
        ] {
            assert!(
                german.contains(&format!("hreflang=\"{language}\" href=\"{address}\"")),
                "{language}",
            );
        }
        assert!(
            page("fr/index.html").contains("hreflang=\"ja\" href=\"https://samrr.ouss.es/ja/\"")
        );

        // What searches the web is told of every page but the one for what is not there.
        let map = page("sitemap.txt");
        assert_eq!(map.lines().count(), LANGUAGES.len() * PAGES.len());
        assert!(map.lines().any(|line| line == "https://samrr.ouss.es/ko/"));
        assert!(!map.contains(MISSING.0));
    }

    #[test]
    fn offers_the_files_of_the_release() {
        let folder = built();

        for (language, _, _) in LANGUAGES {
            let page = folder.path().join(&home(language)[1..]).join("index.html");
            let page = fs::read_to_string(page).unwrap();
            let links = values(&page, "href");

            for file in [
                "x86_64-windows.zip",
                "x86_64-linux.tar.gz",
                "aarch64-macos.tar.gz",
                "x86_64-macos.tar.gz",
            ] {
                let address = format!(
                    "https://github.com/eoussama/samrr/releases/download/v1.2.3/samrr-1.2.3-{file}"
                );

                assert!(links.contains(&address.as_str()), "{language}: {file}");
            }
        }
    }

    #[test]
    fn the_small_samrr_has_all_that_it_says() {
        let script = fs::read_to_string(root().join("website/page.js")).unwrap();
        let asked: Vec<_> = script
            .split('"')
            .skip(1)
            .step_by(2)
            .filter(|text| WORDS.contains(text))
            .collect();

        for (language, _, _) in LANGUAGES {
            let texts = root().join(format!("{WINDOW_TEXTS}/{language}.txt"));
            let texts = fs::read_to_string(texts).unwrap();
            let words = words(&read_texts(&texts).collect()).unwrap();
            let words: BTreeMap<String, String> = serde_json::from_str(&words).unwrap();

            // What is said nowhere would only make the page larger.
            for name in words.keys() {
                let word = name.rsplit_once('.').map_or("", |(word, _)| word);

                assert!(
                    WORDS.contains(&name.as_str()) || WORDS.contains(&word),
                    "{language}: {name}",
                );
            }
            for word in WORDS {
                assert!(asked.contains(&word), "{word} is said nowhere");
                assert!(
                    words.contains_key(word) || words.contains_key(&format!("{word}.other")),
                    "{language}: {word}",
                );
            }
        }
    }

    #[test]
    fn every_language_says_all_that_english_does() {
        // What is in a text beside its words: links, what stands out, and what is filled in.
        let marks = |text: &str| {
            let mut marks: Vec<_> = text
                .split('<')
                .skip(1)
                .filter_map(|rest| rest.split('>').next())
                .chain(
                    text.split('{')
                        .skip(1)
                        .filter_map(|rest| rest.split('}').next()),
                )
                .map(str::to_owned)
                .collect();
            marks.sort();

            marks
        };
        let read = |language: &str| {
            let file = root().join(format!("website/texts/{language}.txt"));
            let file = fs::read_to_string(file).unwrap();

            read_texts(&file)
                .map(|(key, text)| (key.to_owned(), marks(text)))
                .collect::<BTreeMap<_, _>>()
        };
        let english = read(LANGUAGES[0].0);

        for (language, _, _) in LANGUAGES {
            assert_eq!(read(language), english, "{language}");
        }
    }
}
