//! The languages there are.

use serde::{Deserialize, Serialize};

/// A language of the window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    /// The one every other is translated from.
    #[default]
    English,

    /// Which is written from right to left.
    Arabic,

    /// Of Germany, Austria and Switzerland.
    German,

    /// Of Spain and most of America.
    Spanish,

    /// Of France, and of many more.
    French,

    /// Of Italy.
    Italian,

    /// Of Japan.
    Japanese,

    /// Of Korea.
    Korean,

    /// As it is written in China and Singapore.
    SimplifiedChinese,

    /// As it is written in Taiwan, Hong Kong and Macau.
    TraditionalChinese,
}

impl Language {
    /// Every language, in the order they are offered.
    pub const ALL: [Self; 10] = [
        Self::English,
        Self::Arabic,
        Self::German,
        Self::Spanish,
        Self::French,
        Self::Italian,
        Self::Japanese,
        Self::Korean,
        Self::SimplifiedChinese,
        Self::TraditionalChinese,
    ];

    /// What it is called by whoever speaks it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Arabic => "العربية",
            Self::German => "Deutsch",
            Self::Spanish => "Español",
            Self::French => "Français",
            Self::Italian => "Italiano",
            Self::Japanese => "日本語",
            Self::Korean => "한국어",
            Self::SimplifiedChinese => "简体中文",
            Self::TraditionalChinese => "繁體中文",
        }
    }

    /// The name programs know it by.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Arabic => "ar",
            Self::German => "de",
            Self::Spanish => "es",
            Self::French => "fr",
            Self::Italian => "it",
            Self::Japanese => "ja",
            Self::Korean => "ko",
            Self::SimplifiedChinese => "zh-CN",
            Self::TraditionalChinese => "zh-TW",
        }
    }

    /// The language a system speaks, from the name it gives it, such as `fr-CA` or `zh_TW.UTF-8`.
    /// One that Samrr does not speak is as good as English.
    #[must_use]
    pub fn of_system(name: &str) -> Self {
        let name = name.to_lowercase().replace('_', "-");
        let mut parts = name.split(['-', '.', '@']);

        let language = match parts.next().unwrap_or_default() {
            // Where it is spoken says how it is written, unless that is said as well.
            "zh" => {
                let parts: Vec<_> = parts.collect();
                let is = |wanted: &[&str]| parts.iter().any(|part| wanted.contains(part));

                return if is(&["hant"]) || !is(&["hans"]) && is(&["tw", "hk", "mo"]) {
                    Self::TraditionalChinese
                } else {
                    Self::SimplifiedChinese
                };
            }
            language => language,
        };

        Self::ALL
            .into_iter()
            .find(|it| it.code() == language)
            .unwrap_or_default()
    }

    /// Whether it is written from right to left.
    #[must_use]
    pub fn is_from_the_right(self) -> bool {
        self == Self::Arabic
    }

    /// The way a number of things is counted in it, which is how the name of a text about them
    /// ends.
    pub(crate) fn way_to_count(self, number: usize) -> &'static str {
        match (self, number) {
            (
                Self::Japanese | Self::Korean | Self::SimplifiedChinese | Self::TraditionalChinese,
                _,
            ) => "other",
            (Self::French, 0 | 1) | (_, 1) => "one",
            (Self::Arabic, 2) => "two",
            (Self::Arabic, _) => match number % 100 {
                3..=10 => "few",
                11..=99 => "many",
                _ => "other",
            },
            _ => "other",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_language_of_a_system() {
        for (name, language) in [
            ("en-US", Language::English),
            ("fr_CA.UTF-8", Language::French),
            ("AR-EG", Language::Arabic),
            ("de", Language::German),
            ("zh-CN", Language::SimplifiedChinese),
            ("zh", Language::SimplifiedChinese),
            ("zh_TW.UTF-8", Language::TraditionalChinese),
            ("zh-HK", Language::TraditionalChinese),
            ("zh-Hant-SG", Language::TraditionalChinese),
            ("zh-Hans-HK", Language::SimplifiedChinese),
            ("nl-NL", Language::English),
            ("C", Language::English),
            ("", Language::English),
        ] {
            assert_eq!(Language::of_system(name), language, "{name}");
        }
    }

    #[test]
    fn every_language_has_names_of_its_own() {
        for of in [Language::name, Language::code] {
            let names = std::collections::HashSet::from(Language::ALL.map(of));

            assert_eq!(names.len(), Language::ALL.len());
        }
    }

    #[test]
    fn counts_the_way_each_language_does() {
        let ways = |language: Language, numbers: &[usize]| -> Vec<_> {
            let ways = numbers.iter().map(|number| language.way_to_count(*number));

            ways.collect()
        };

        assert_eq!(
            ways(Language::English, &[0, 1, 2]),
            ["other", "one", "other"]
        );
        assert_eq!(ways(Language::French, &[0, 1, 2]), ["one", "one", "other"]);
        assert_eq!(ways(Language::Korean, &[0, 1, 2]), ["other"; 3]);
        assert_eq!(
            ways(Language::Arabic, &[0, 1, 2, 3, 10, 11, 99, 100, 102, 103]),
            [
                "other", "one", "two", "few", "few", "many", "many", "other", "other", "few"
            ],
        );
    }
}
