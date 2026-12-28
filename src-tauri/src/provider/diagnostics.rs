use super::*;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;
fn tokens(value: &Value) -> Option<u64> {
    value.as_u64().filter(|v| *v <= MAX_SAFE_INTEGER)
}

#[derive(Default, Serialize, Debug, PartialEq)]
pub(super) struct Usage {
    input: Option<u64>,
    output: Option<u64>,
    usd: Option<f64>,
}

impl Usage {
    pub(super) fn api(data: &Value) -> Self {
        Self {
            input: tokens(&data["usage"]["prompt_tokens"]),
            output: tokens(&data["usage"]["completion_tokens"]),
            usd: None,
        }
    }

    pub(super) fn ollama(data: &Value) -> Self {
        Self {
            input: tokens(&data["prompt_eval_count"]),
            output: tokens(&data["eval_count"]),
            usd: None,
        }
    }

    pub(super) fn cli(data: &Value) -> Self {
        Self {
            input: tokens(&data["usage"]["input_tokens"]),
            output: tokens(&data["usage"]["output_tokens"]),
            usd: data["total_cost_usd"]
                .as_f64()
                .filter(|n| n.is_finite() && *n >= 0.0),
        }
    }
}

#[derive(Serialize)]
struct Attempt {
    service: &'static str,
    model: Option<String>,
    at: u64,
    elapsed: u128,
    usage: Usage,
    issue: Option<&'static str>,
}

#[derive(Default, Serialize)]
pub struct History {
    enabled: bool,
    rows: VecDeque<Attempt>,
    #[serde(skip)]
    generation: u64,
}

impl History {
    fn configure(&mut self, enabled: Option<bool>, clear: bool) {
        if let Some(value) = enabled {
            self.enabled = value;
        }
        if clear || !self.enabled {
            self.generation += 1;
            self.rows.clear();
        }
    }

    fn push(&mut self, generation: u64, row: Attempt) {
        if self.enabled && generation == self.generation {
            self.rows.truncate(49);
            self.rows.push_front(row);
        }
    }
}

static HISTORY: Mutex<History> = Mutex::new(History {
    enabled: false,
    rows: VecDeque::new(),
    generation: 0,
});

#[tauri::command]
pub fn model_history(enabled: Option<bool>, clear: bool) -> Result<Value, String> {
    let mut history = HISTORY.lock().map_err(|_| "检测失败。")?;
    history.configure(enabled, clear);
    serde_json::to_value(&*history).map_err(|_| "检测失败。".into())
}

pub(super) fn record(
    provider: Provider,
    call: impl FnOnce(Provider, &mut Usage) -> Result<String, String>,
) -> Result<String, String> {
    let mut usage = Usage::default();
    let Some(generation) = HISTORY
        .lock()
        .ok()
        .filter(|h| h.enabled)
        .map(|h| h.generation)
    else {
        return call(provider, &mut usage);
    };
    let (service, model) = match &provider {
        Provider::OpenAI { model, .. } => ("API", Some(model)),
        Provider::Ollama { model } => ("Ollama", Some(model)),
        Provider::Antigravity { model, .. } => ("Antigravity CLI", model.as_ref()),
        Provider::Claude { model, .. } => ("Claude Code", model.as_ref()),
        Provider::Codex { model, .. } => ("Codex CLI", model.as_ref()),
        Provider::CodeBuddy { model, .. } => ("CodeBuddy CLI", model.as_ref()),
    };
    let model = model.and_then(|m| model_name(m).ok()).map(str::to_owned);
    let start = Instant::now();
    let result = call(provider, &mut usage);
    let row = Attempt {
        service,
        model,
        usage,
        at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        elapsed: start.elapsed().as_millis(),
        issue: result.as_ref().err().map(|e| issue(e)),
    };
    if let Ok(mut history) = HISTORY.lock() {
        history.push(generation, row);
    }
    result
}

// Keep only a fixed recovery category, even if a future adapter returns free text.
pub(super) fn issue(message: &str) -> &'static str {
    match message {
        "本机 CLI 尚未登录，请先完成登录。"
        | "认证失败，请检查密钥或访问权限。"
        | "请为当前服务地址保存密钥，并允许访问系统凭据。" => "auth",
        "服务繁忙或额度不足。"
        | "当前模型额度已用尽，请切换模型或等待额度恢复。"
        | "服务暂时限流，请稍后重试。" => "limit",
        api::TIMEOUT | "本机 CLI 未按时完成，输入已保留。" => "timeout",
        "服务暂时不可用，请稍后重试。" => "service",
        "Codex 超时或进程异常。原文已保留。" => "process",
        "无法连接服务，请检查服务地址和模型支持。"
        | "无法连接本机 Ollama，请确认服务已启动且安装了该模型。" => {
            "offline"
        }
        "模型服务未返回有效数据。"
        | "模型响应格式无效。"
        | "Claude Code 输出格式无效。"
        | "CodeBuddy 输出格式不兼容。"
        | "未收到模型回复。"
        | "没有收到模型回复。" => "format",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_does_not_forward_unrecognized_details() {
        assert_eq!(issue(api::TIMEOUT), "timeout");
        assert_eq!(issue("本机 CLI 尚未登录，请先完成登录。"), "auth");
        assert_eq!(issue("服务暂时限流，请稍后重试。"), "limit");
        assert_eq!(issue("private prompt or stderr"), "other");
    }

    #[test]
    fn only_explicit_fields() {
        assert_eq!(
            Usage::api(&json!({"usage":{"total_tokens":4,"prompt_tokens":-1}})),
            Usage::default()
        );
        assert_eq!(Usage::ollama(&json!({"eval_count":0})).output, Some(0));
        let cli = Usage::cli(
            &json!({"usage":{"input_tokens":8},"total_cost_usd":0.07,"result":"private"}),
        );
        assert_eq!(cli.input, Some(8));
        assert_eq!(cli.usd, Some(0.07));
        assert!(!json!(cli).to_string().contains("private"));
    }

    #[test]
    fn clear_and_disable_invalidate_in_flight_calls() {
        let mut h = History::default();
        let row = |at| Attempt {
            at,
            elapsed: 1,
            service: "API",
            model: None,
            issue: None,
            usage: Usage::default(),
        };
        h.push(0, row(0));
        assert!(h.rows.is_empty());
        h.configure(Some(true), false);
        for n in 0..60 {
            h.push(0, row(n));
        }
        assert_eq!(h.rows.len(), 50);
        assert_eq!(h.rows.front().unwrap().at, 59);
        h.configure(None, true);
        h.push(0, row(61));
        assert!(h.rows.is_empty());
        h.push(1, row(62));
        assert_eq!(h.rows.len(), 1);
        h.configure(Some(false), false);
        h.configure(Some(true), false);
        h.push(1, row(63));
        assert!(h.rows.is_empty());
    }
}
