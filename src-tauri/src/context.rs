//! Offline Pi model metadata. A CLI alias or proxy is not proof of a model's
//! real window. Keep local cost/transport limits even for very large windows.
use crate::provider::Provider;
use serde_json::Value;
use std::sync::OnceLock;

#[derive(Clone, Copy)]
pub(crate) struct Budget {
    pub tokens: usize,
    pub bytes: usize,
}

impl Budget {
    pub fn model(p: &Provider) -> Self {
        static WINDOWS: OnceLock<Value> = OnceLock::new();
        let table = WINDOWS.get_or_init(|| {
            serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/windows.json")))
                .expect("Pi window metadata")
        });
        let key = match p {
            Provider::OpenAI { base, model }
                if base.trim_end_matches('/') == "https://api.openai.com/v1" =>
            {
                Some(("openai", model))
            }
            Provider::Claude {
                model: Some(name), ..
            } => Some(("claude", name)),
            Provider::Codex {
                model: Some(name), ..
            } => Some(("codex", name)),
            _ => None,
        };
        let window = key.and_then(|(kind, name)| table[kind][name].as_u64());
        Self::window(window)
    }
    pub fn window(window: Option<u64>) -> Self {
        // Leave a quarter for response and provider-specific overhead. For
        // unknown endpoints keep the original 40 KiB wire guard as well.
        let size = window.unwrap_or(16384) as usize;
        Self {
            tokens: (size - size / 4).min(32768),
            bytes: if window.is_some() {
                96 * 1024
            } else {
                40 * 1024
            },
        }
    }
    pub fn fits(self, text: &str) -> bool {
        text.len() <= self.bytes && estimate(text) <= self.tokens
    }
    pub fn minus(self, text: &str) -> Self {
        Self {
            tokens: self.tokens.saturating_sub(estimate(text)),
            bytes: self.bytes.saturating_sub(text.len()),
        }
    }
    pub fn portion(self, num: usize, den: usize) -> Self {
        Self {
            tokens: self.tokens * num / den,
            bytes: self.bytes * num / den,
        }
    }
}

// Estimate only. Don't charge a Chinese sentence as if it were English prose.
pub(crate) fn estimate(s: &str) -> usize {
    let mut units = 0usize;
    for c in s.chars() {
        units += match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | ' ' => 1,
            c if c.is_ascii() => 2,
            '\u{3400}'..='\u{9fff}' => 4,
            _ => 6,
        }
    }
    units.div_ceil(3)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry_and_unknown_routes_have_distinct_limits() {
        let known = Budget::model(&Provider::OpenAI {
            base: "https://api.openai.com/v1".into(),
            model: "gpt-4o".into(),
        });
        let proxy = Budget::model(&Provider::OpenAI {
            base: "https://example.test/v1".into(),
            model: "gpt-4o".into(),
        });
        assert!(known.tokens > proxy.tokens);
        assert!(Budget::window(Some(8192)).tokens < proxy.tokens);
        assert!(estimate("中文") > estimate("en"));
    }
}
