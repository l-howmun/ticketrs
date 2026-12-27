use std::collections::BTreeMap;
use std::fs;
use std::sync::OnceLock;

use laravel::http::Request;
use serde::Serialize;
use serde_json::Value;

pub const LOCALE_COOKIE: &str = "ticketrs_locale";

#[derive(Clone, Debug, Serialize)]
pub struct LocaleOption {
    pub code: String,
    pub label: String,
}

struct LocaleCatalog {
    options: Vec<LocaleOption>,
    messages: BTreeMap<String, BTreeMap<String, String>>,
}

static CATALOG: OnceLock<LocaleCatalog> = OnceLock::new();

fn catalog() -> &'static LocaleCatalog {
    CATALOG.get_or_init(load_catalog)
}

fn locale_of(file: &str) -> Option<&str> {
    file.strip_suffix(".json")
        .filter(|_| !file.starts_with('.') && !file.contains('/'))
}

fn normalize_key(locale: &str) -> String {
    locale.replace('-', "_").to_lowercase()
}

fn load_catalog() -> LocaleCatalog {
    let mut messages: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut codes: Vec<String> = Vec::new();
    let lang_dir = laravel::config().app.base_path.join("lang");

    if let Ok(entries) = fs::read_dir(&lang_dir) {
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                continue;
            };
            let Some(locale) = locale_of(name) else {
                continue;
            };
            let Ok(raw) = fs::read(entry.path()) else {
                continue;
            };
            let Ok(Value::Object(map)) = serde_json::from_slice::<Value>(&raw) else {
                continue;
            };

            let mut strings = BTreeMap::new();
            for (key, value) in map {
                if let Value::String(text) = value
                    && !text.is_empty()
                {
                    strings.insert(key, text);
                }
            }

            let normalized = normalize_key(locale);
            if !codes.contains(&normalized) {
                codes.push(normalized.clone());
            }
            messages.insert(normalized, strings);
        }
    }

    if !codes.iter().any(|code| code == "en") {
        codes.push("en".to_owned());
    }

    codes.sort_by(|a, b| locale_sort_key(a).cmp(&locale_sort_key(b)));

    let options = codes
        .into_iter()
        .map(|code| LocaleOption {
            label: locale_label(&code),
            code,
        })
        .collect();

    LocaleCatalog { options, messages }
}

fn locale_sort_key(code: &str) -> (u8, &str) {
    match code {
        "en" => (0, code),
        "ms" => (1, code),
        "id" => (2, code),
        "zh" => (3, code),
        "th" => (4, code),
        "vi" => (5, code),
        _ => (6, code),
    }
}

fn locale_label(code: &str) -> String {
    match code {
        "en" => "English".to_owned(),
        "ms" => "Bahasa Melayu".to_owned(),
        "id" => "Bahasa Indonesia".to_owned(),
        "zh" => "中文".to_owned(),
        "zh_cn" => "简体中文".to_owned(),
        "zh_tw" => "繁體中文".to_owned(),
        "th" => "ไทย".to_owned(),
        "vi" => "Tiếng Việt".to_owned(),
        "ta" => "தமிழ்".to_owned(),
        "es" => "Español".to_owned(),
        "fr" => "Français".to_owned(),
        "ja" => "日本語".to_owned(),
        "ko" => "한국어".to_owned(),
        other => other.replace('_', "-").to_ascii_uppercase(),
    }
}

pub fn available_locales() -> Vec<LocaleOption> {
    catalog().options.clone()
}

pub fn normalize_supported_locale(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let normalized = normalize_key(trimmed);
    let catalog = catalog();

    if catalog.messages.contains_key(&normalized) || normalized == "en" {
        return Some(normalized);
    }

    let mut candidate = normalized.as_str();
    while let Some((prefix, _)) = candidate.rsplit_once('_') {
        if catalog.messages.contains_key(prefix) || prefix == "en" {
            return Some(prefix.to_owned());
        }
        candidate = prefix;
    }

    None
}

pub fn resolve_request_locale(request: &Request) -> String {
    if let Some(cookie_locale) = request.cookie(LOCALE_COOKIE)
        && let Some(supported) = normalize_supported_locale(&cookie_locale)
    {
        return supported;
    }

    let preferred = request.preferred_locale();
    normalize_supported_locale(&preferred).unwrap_or_else(|| laravel::config().app.locale.clone())
}

pub fn frontend_messages(active_locale: &str, fallback_locale: &str) -> BTreeMap<String, String> {
    let active = normalize_key(active_locale);
    if active == "en" || active.starts_with("en_") {
        return BTreeMap::new();
    }

    let catalog = catalog();
    let mut merged = BTreeMap::new();

    let fallback = normalize_key(fallback_locale);
    if fallback != "en" && !fallback.starts_with("en_") {
        merge_locale_chain(&catalog.messages, &fallback, &mut merged);
    }
    merge_locale_chain(&catalog.messages, &active, &mut merged);

    merged
}

fn merge_locale_chain(
    all_messages: &BTreeMap<String, BTreeMap<String, String>>,
    locale: &str,
    target: &mut BTreeMap<String, String>,
) {
    let mut chain = Vec::new();
    let mut candidate = locale;
    loop {
        chain.push(candidate);
        match candidate.rsplit_once('_') {
            Some((prefix, _)) => candidate = prefix,
            None => break,
        }
    }

    for key in chain.into_iter().rev() {
        if let Some(entries) = all_messages.get(key) {
            for (k, v) in entries {
                target.insert(k.clone(), v.clone());
            }
        }
    }
}

pub fn intl_locale(active_locale: &str, default_intl_locale: &str) -> String {
    let normalized = active_locale.trim().replace('_', "-");
    if normalized.contains('-') {
        return normalized;
    }

    if let Some((_, region)) = default_intl_locale.trim().replace('_', "-").split_once('-')
        && !region.is_empty()
    {
        return format!("{normalized}-{region}");
    }

    normalized
}

pub fn html_lang(active_locale: &str) -> String {
    active_locale.trim().replace('_', "-")
}
