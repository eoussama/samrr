//! Putting together the website.

use std::path::{Path, PathBuf};
use std::{fs, io};

/// Where the website is put.
const FOLDER: &str = "dist/website";

/// Every page, with its title and what it says it is about. What is in each is the file of its
/// name.
const PAGES: [(&str, &str, &str); 4] = [
    (
        "index.html",
        "Samrr: manage your Steam achievements and statistics",
        "Unlock, lock and edit the achievements and statistics of your Steam games, and see every change before Steam does. Free and open source, for Windows, Linux and macOS.",
    ),
    (
        "disclaimer.html",
        "Disclaimer - Samrr",
        "What to know about the rules of Steam and of its games before you use Samrr.",
    ),
    (
        "privacy.html",
        "Privacy policy - Samrr",
        "Samrr collects nothing about you. What it reads, saves and sends, and to whom.",
    ),
    (
        "404.html",
        "No such page - Samrr",
        "There is no page at this address.",
    ),
];

/// What the pages use, and what it is called there.
const FILES: [(&str, &str); 9] = [
    ("website/style.css", "style.css"),
    ("website/download.js", "download.js"),
    ("website/robots.txt", "robots.txt"),
    ("website/social.png", "social.png"),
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
    let layout = fs::read_to_string(root.join("website/layout.html"))?;

    fs::create_dir_all(&folder)?;

    for (name, title, description) in PAGES {
        let content = fs::read_to_string(root.join("website/pages").join(name))?;
        let page = layout
            .replace("{title}", title)
            .replace("{description}", description)
            .replace("{content}", content.trim_end())
            .replace("{version}", version);

        fs::write(folder.join(name), page)?;
    }

    for (from, to) in FILES {
        fs::copy(root.join(from), folder.join(to))?;
    }

    Ok(folder)
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    /// The values that the pages give one of their properties, as `href` is one.
    fn values<'a>(page: &'a str, property: &str) -> Vec<&'a str> {
        page.split(&format!(" {property}=\""))
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect()
    }

    #[test]
    fn every_page_is_whole_and_leads_somewhere() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let built = tempdir().unwrap();
        let folder = build(root, Some(built.path()), "1.2.3").unwrap();

        for (name, title, _) in PAGES {
            let page = fs::read_to_string(folder.join(name)).unwrap();
            assert!(page.contains(&format!("<title>{title}</title>")), "{name}");
            assert!(!page.contains('{'), "{name} has something left to fill in");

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

            // What every page has to lead to.
            for link in [
                "/disclaimer.html",
                "/privacy.html",
                "https://to.ouss.es/tip",
            ] {
                assert!(values(&page, "href").contains(&link), "{name}: {link}");
            }

            let used = ["href", "src", "srcset"].map(|property| values(&page, property));
            for link in used.iter().flatten().filter(|link| link.starts_with('/')) {
                let (path, place) = link.split_once('#').unwrap_or((link, ""));
                let path = match path {
                    "/" => "index.html",
                    path => &path[1..],
                };
                let target = fs::read(folder.join(path));

                assert!(target.is_ok(), "{name} leads to {link}, which is not there");
                assert!(
                    String::from_utf8_lossy(&target.unwrap()).contains(&format!("id=\"{place}\""))
                        || place.is_empty(),
                    "{name} leads to {link}, which has no such place",
                );
            }

            // Nothing comes from anywhere else, as the privacy policy says.
            for source in used[1].iter().chain(&used[2]) {
                assert!(source.starts_with('/'), "{name} loads {source}");
            }
        }
    }

    #[test]
    fn offers_the_files_of_the_release() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let built = tempdir().unwrap();
        let folder = build(root, Some(built.path()), "1.2.3").unwrap();
        let page = fs::read_to_string(folder.join("index.html")).unwrap();

        for file in [
            "x86_64-windows.zip",
            "x86_64-linux.tar.gz",
            "aarch64-macos.tar.gz",
            "x86_64-macos.tar.gz",
        ] {
            let address = format!(
                "https://github.com/eoussama/samrr/releases/download/v1.2.3/samrr-1.2.3-{file}"
            );

            assert!(values(&page, "href").contains(&address.as_str()), "{file}");
        }
    }
}
