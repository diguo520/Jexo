//! Screenshot translation through the user's own API: DeepL or any OpenAI-compatible endpoint.

use std::io::Write;
use std::process::{Command, Stdio};

use gpui_kit::App;
use serde_json::{Value, json};

use crate::i18n::tr;
use crate::settings::{self, TranslateProvider};

/// Target languages offered in Settings, with names in their own language.
pub const TARGETS: &[(&str, &str)] = &[
    ("zh-Hans", "简体中文"),
    ("zh-Hant", "繁體中文"),
    ("en", "English"),
    ("ru", "Русский"),
    ("ja", "日本語"),
    ("ko", "한국어"),
];

pub fn system_language() -> String {
    normalise(&sys_locale::get_locale().unwrap_or_else(|| "en".into())).to_string()
}

fn normalise(tag: &str) -> &str {
    let lower = tag.to_ascii_lowercase();
    if lower.starts_with("zh") {
        if lower.contains("tw") || lower.contains("hk") || lower.contains("mo") || lower.contains("hant") { "zh-Hant" } else { "zh-Hans" }
    } else if lower.starts_with("en") {
        "en"
    } else if lower.starts_with("ru") {
        "ru"
    } else if lower.starts_with("ja") {
        "ja"
    } else if lower.starts_with("ko") {
        "ko"
    } else {
        tag
    }
}

pub fn target(cx: &App) -> String {
    settings::get(cx).translate_to.clone().unwrap_or_else(system_language)
}

/// Everything one translation request needs, decrypted for the moment it is used.
#[derive(Clone)]
pub struct Config {
    pub provider: TranslateProvider,
    pub key: String,
    pub endpoint: String,
    pub model: String,
    pub to: String,
}

impl Config {
    pub fn load(cx: &App) -> Self {
        let s = settings::get(cx);
        Self {
            provider: s.translate_provider,
            key: crate::secret::unprotect(&s.translate_key).trim().to_string(),
            endpoint: s.translate_endpoint.trim().to_string(),
            model: s.translate_model.trim().to_string(),
            to: target(cx),
        }
    }
}

pub fn translate_text(text: &str, cfg: &Config) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(tr!("No text detected").to_string());
    }
    if cfg.key.is_empty() {
        return Err(tr!("Set a translation API key in Settings").to_string());
    }
    match cfg.provider {
        TranslateProvider::DeepL => deepl(text, cfg),
        TranslateProvider::OpenAi => openai(text, cfg),
    }
}

fn deepl(text: &str, cfg: &Config) -> Result<String, String> {
    let url = if cfg.key.ends_with(":fx") { "https://api-free.deepl.com/v2/translate" } else { "https://api.deepl.com/v2/translate" };
    let target = match cfg.to.as_str() {
        "zh-Hans" | "zh-Hant" => "ZH",
        "en" => "EN",
        "ru" => "RU",
        "ja" => "JA",
        "ko" => "KO",
        other => other,
    };
    let body = format!("text={}&target_lang={}", enc(text), enc(target));
    let headers = [("Authorization", format!("DeepL-Auth-Key {}", cfg.key)), ("Content-Type", "application/x-www-form-urlencoded".into())];
    let out = request(url, &headers, body.as_bytes())?;
    let v: Value = serde_json::from_str(&out).map_err(|_| out.clone())?;
    v["translations"][0]["text"].as_str().map(str::to_string).ok_or_else(|| err_text(&v))
}

fn openai(text: &str, cfg: &Config) -> Result<String, String> {
    let base = if cfg.endpoint.is_empty() { "https://api.openai.com/v1" } else { cfg.endpoint.trim_end_matches('/') };
    let url = if base.ends_with("/chat/completions") { base.to_string() } else { format!("{base}/chat/completions") };
    let model = if cfg.model.is_empty() { "gpt-4o-mini" } else { cfg.model.as_str() };
    let prompt = format!(
        "Translate the following text into {}. Keep the original meaning and line breaks. Reply with the translation only, with no quotes or notes:\n\n{text}",
        lang_name(&cfg.to)
    );
    let body = json!({"model": model, "temperature": 0, "messages": [{"role": "user", "content": prompt}]}).to_string();
    let headers = [("Authorization", format!("Bearer {}", cfg.key)), ("Content-Type", "application/json".into())];
    let out = request(&url, &headers, body.as_bytes())?;
    let v: Value = serde_json::from_str(&out).map_err(|_| out.clone())?;
    if let Some(msg) = v["error"]["message"].as_str() {
        return Err(msg.to_string());
    }
    v["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| err_text(&v))
}

fn lang_name(code: &str) -> &str {
    match code {
        "zh-Hans" | "zh-Hant" => "Simplified Chinese",
        "en" => "English",
        "ru" => "Russian",
        "ja" => "Japanese",
        "ko" => "Korean",
        other => other,
    }
}

fn err_text(v: &Value) -> String {
    v["message"]
        .as_str()
        .or_else(|| v["error"]["message"].as_str())
        .map(str::to_string)
        .unwrap_or_else(|| v.to_string())
}

fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn request(url: &str, headers: &[(&str, String)], body: &[u8]) -> Result<String, String> {
    let root = std::env::var_os("SystemRoot").map_or_else(|| std::path::PathBuf::from(r"C:\Windows"), std::path::PathBuf::from);
    let mut cmd = Command::new(root.join(r"System32\curl.exe"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.args(["-sS", "--max-time", "60", "-X", "POST"]);
    for (k, v) in headers {
        cmd.arg("-H").arg(format!("{k}: {v}"));
    }
    cmd.args(["--data-binary", "@-"]).arg(url);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(body);
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.status.success() || stdout.trim().is_empty() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() { tr!("The translation service didn't answer").to_string() } else { stderr });
    }
    Ok(stdout)
}
