//! Jexo's interface languages. The English text in the source is the key into `locales/*.json`.
//! A key can start with a context, as in `menu|Edit`, where one English word needs several translations.
//! Technical details after a colon in an error, and what goes to stderr, stay English.

use std::collections::HashMap;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU8, Ordering};

use gpui_kit::{App, SharedString};
use serde::{Deserialize, Serialize};

type Translations = LazyLock<HashMap<String, String>>;

static CHINESE: Translations = LazyLock::new(|| parse(include_str!("../locales/zh-Hans.json")));
static RUSSIAN: Translations = LazyLock::new(|| parse(include_str!("../locales/ru.json")));

fn parse(json: &str) -> HashMap<String, String> {
    serde_json::from_str(json).expect("locales are valid")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "zh-Hans")]
    Chinese,
    #[serde(rename = "ru")]
    Russian,
}

static CURRENT: AtomicU8 = AtomicU8::new(Language::English as u8);

impl Language {
    pub const ALL: [Language; 3] = [Language::English, Language::Chinese, Language::Russian];

    /// In the language itself, so its readers find it whatever Jexo shows now.
    pub fn name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Chinese => "简体中文",
            Language::Russian => "Русский",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Chinese => "zh-Hans",
            Language::Russian => "ru",
        }
    }

    fn translations(self) -> Option<&'static Translations> {
        match self {
            Language::English => None,
            Language::Chinese => Some(&CHINESE),
            Language::Russian => Some(&RUSSIAN),
        }
    }

    /// `None` for Traditional Chinese too: its readers may prefer the next language on their list.
    fn from_tag(tag: &str) -> Option<Language> {
        let tag = tag.to_lowercase().replace('_', "-");
        let parts: Vec<&str> = tag.split('-').collect();
        let traditional = parts.contains(&"hant") || !parts.contains(&"hans") && parts.iter().any(|p| matches!(*p, "tw" | "hk" | "mo"));
        match parts[0] {
            "en" => Some(Language::English),
            "zh" if !traditional => Some(Language::Chinese),
            "ru" => Some(Language::Russian),
            _ => None,
        }
    }
}

/// The first of the system's preferred languages that Jexo speaks.
fn preferred(tags: impl IntoIterator<Item = String>) -> Language {
    tags.into_iter().find_map(|tag| Language::from_tag(&tag)).unwrap_or(Language::English)
}

pub fn current() -> Language {
    let now = CURRENT.load(Ordering::Relaxed);
    Language::ALL.into_iter().find(|l| *l as u8 == now).unwrap_or(Language::English)
}

/// Takes the language from the settings. `crate::apply_language` also updates what is on screen.
pub fn apply(cx: &App) {
    let language = crate::settings::get(cx).language.unwrap_or_else(|| preferred(sys_locale::get_locales()));
    CURRENT.store(language as u8, Ordering::Relaxed);
    // GPUI's own menus and pickers.
    gpui_kit::component::set_locale(if language == Language::Chinese { "zh-CN" } else { language.tag() });
}

pub fn translate(key: &'static str) -> &'static str {
    match current().translations().and_then(|all| all.get(key)) {
        Some(text) => text,
        None => key.split_once('|').map_or(key, |(_, text)| text),
    }
}

/// Text in the current language: `tr!("Copied {color}", color = hex)`.
macro_rules! tr {
    ($key:literal) => { $crate::i18n::translate($key) };
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::translate($key).to_string()$(.replace(concat!("{", stringify!($name), "}"), &$value.to_string()))+
    };
}
pub(crate) use tr;

/// Text in a constant, translated when shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Text(pub &'static str);

impl Text {
    pub fn get(self) -> &'static str {
        translate(self.0)
    }
}

impl From<Text> for SharedString {
    fn from(text: Text) -> Self {
        text.get().into()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use super::*;

    /// Every key in `tr!("…")` and `Text("…")`, on every platform.
    fn keys(dir: &Path, found: &mut BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if entry.is_dir() {
                keys(&entry, found);
            } else if entry.extension().is_some_and(|e| e == "rs") && !entry.ends_with("i18n.rs") {
                let source = std::fs::read_to_string(&entry).unwrap().replace("include_str!(", "");
                for call in ["tr!(", "Text("] {
                    let literals = source.split(call).skip(1).filter_map(|rest| rest.trim_start().strip_prefix('"')?.split_once('"'));
                    found.extend(literals.map(|(key, _)| key.to_string()));
                }
            }
        }
    }

    fn placeholders(text: &str) -> BTreeSet<&str> {
        text.split('{').skip(1).filter_map(|rest| Some(rest.split_once('}')?.0)).collect()
    }

    #[test]
    fn every_text_is_translated() {
        let mut used = BTreeSet::new();
        keys(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut used);
        assert!(used.len() > 200, "found only {} texts", used.len());
        for language in Language::ALL {
            let Some(all) = language.translations() else { continue };
            let translated: BTreeSet<String> = all.keys().cloned().collect();
            let missing: Vec<_> = used.difference(&translated).collect();
            let unused: Vec<_> = translated.difference(&used).collect();
            assert!(missing.is_empty() && unused.is_empty(), "{}: missing {missing:#?}, unused {unused:#?}", language.tag());
            for (key, text) in all.iter() {
                assert!(!text.is_empty(), "{}: {key:?} is empty", language.tag());
                assert_eq!(placeholders(key), placeholders(text), "{}: {key:?}", language.tag());
            }
        }
    }

    #[test]
    fn the_system_language_is_the_first_jexo_speaks() {
        let pick = |tags: &[&str]| preferred(tags.iter().map(|t| t.to_string()));
        assert_eq!(pick(&["ru-RU", "en-US"]), Language::Russian);
        assert_eq!(pick(&["de-DE", "zh-Hans-CN", "en"]), Language::Chinese);
        assert_eq!(pick(&["zh-CN"]), Language::Chinese);
        assert_eq!(pick(&["zh_SG"]), Language::Chinese);
        assert_eq!(pick(&["zh-Hant-TW", "ru"]), Language::Russian);
        assert_eq!(pick(&["zh-HK"]), Language::English);
        assert_eq!(pick(&["zh-Hans-HK"]), Language::Chinese);
        assert_eq!(pick(&["fr-FR"]), Language::English);
        assert_eq!(pick(&[]), Language::English);
    }

    #[test]
    fn settings_store_languages_as_tags() {
        for language in Language::ALL {
            assert_eq!(serde_json::to_string(&language).unwrap(), format!("{:?}", language.tag()));
        }
    }

    #[test]
    fn english_drops_the_context() {
        assert_eq!(translate("menu|Edit"), "Edit");
        assert_eq!(tr!("{n} s", n = 5), "5 s");
    }
}
