//! Only portable WebView fields cross devices. Never inspect the keyring,
//! provider definitions, CLI paths, authorization state or arbitrary storage.
use super::{Failure, Result};
use std::collections::BTreeMap;

pub type Preferences = BTreeMap<String, String>;

fn id(text: &str) -> bool {
    text.parse::<u64>()
        .is_ok_and(|n| n > 0 && n <= 9_007_199_254_740_991 && n.to_string() == text)
}

fn allowed(key: &str, value: &str) -> bool {
    let string = || serde_json::from_str::<String>(value).ok();
    match key {
        "language" => matches!(value, "system" | "zh-CN" | "en"),
        "name" => string().is_some_and(|v| v.chars().count() <= 32),
        "avatar" => {
            value.len() < 256 * 1024
                && string().is_some_and(|v| {
                    v.is_empty()
                        || v.strip_prefix("data:image/png;base64,").is_some_and(|s| {
                            s.starts_with("iVBORw0KGgo")
                                && s.bytes()
                                    .all(|c| c.is_ascii_alphanumeric() || b"+/=".contains(&c))
                        })
                })
        }
        "layout" => matches!(value, r#""board""# | r#""list""#),
        "recentPanel" => matches!(value, "true" | "false"),
        "thread" | "paper" | "quoteMessage" | "scope" => value == "0" || id(value),
        "recent" => serde_json::from_str::<Vec<u64>>(value)
            .is_ok_and(|v| v.len() <= 30 && v.iter().all(|n| id(&n.to_string()))),
        "read" => serde_json::from_str::<BTreeMap<String, u64>>(value)
            .is_ok_and(|v| v.iter().all(|(k, n)| id(k) && *n <= 9_007_199_254_740_991)),
        "chat" => true,
        _ if key.strip_prefix("draft.").is_some_and(id) => true,
        _ if key.strip_prefix("quote.").is_some_and(id) => string().is_some(),
        _ => false,
    }
}

pub(super) fn validate(prefs: &Preferences) -> Result<()> {
    if prefs.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>() > 8 * 1024 * 1024
        || !prefs.iter().all(|(k, v)| allowed(k, v))
    {
        return Err(Failure::Preferences);
    }
    Ok(())
}
