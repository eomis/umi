use super::*;
use std::{
    io::{BufRead, BufReader, Read},
    sync::mpsc::sync_channel,
};

#[derive(Serialize, Debug)]
pub struct Window {
    pub(super) remaining: u64,
    minutes: Option<u64>,
    reset: Option<u64>,
}
fn limits(v: &Value) -> Vec<Window> {
    let bucket = v["rateLimitsByLimitId"]
        .get("codex")
        .filter(|b| b.is_object())
        .unwrap_or(&v["rateLimits"]);
    ["primary", "secondary"]
        .iter()
        .filter_map(|k| {
            let r = &bucket[*k];
            let used = r["usedPercent"].as_u64()?;
            if used > 100 {
                return None;
            }
            Some(Window {
                remaining: 100 - used,
                minutes: r["windowDurationMins"]
                    .as_u64()
                    .filter(|v| *v > 0 && *v <= 9_007_199_254_740_991),
                reset: r["resetsAt"]
                    .as_u64()
                    .filter(|v| (1..=253_402_300_799).contains(v)),
            })
        })
        .collect()
}
#[derive(Serialize, Debug)]
pub struct Probe {
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub(super) efforts: std::collections::BTreeMap<String, Vec<Effort>>,
    pub(super) limits: Vec<Window>,
    pub(super) version: String,
    pub(super) status: String,
    pub(super) models: Vec<String>,
}
pub fn catalog(provider: Provider) -> Result<Probe, String> {
    match provider {
        Provider::Antigravity { path, .. } => {
            antigravity::catalog(trusted(&path, "Antigravity CLI")?)
        }
        Provider::Codex { path, .. } => {
            codex_probe(trusted(&path, "Codex CLI")?, Duration::from_secs(12), true)
        }
        Provider::Claude { path, .. } => {
            trusted(&path, "Claude Code")?;
            Ok(Probe {
                efforts: Default::default(),
                limits: vec![],
                version: String::new(),
                status: String::new(),
                models: claude::aliases(),
            })
        }
        Provider::CodeBuddy { path, .. } => codebuddy::catalog(trusted(&path, "CodeBuddy CLI")?),
        _ => Err("仅适用于本机工具。".into()),
    }
}
pub fn probe(provider: Provider) -> Result<Probe, String> {
    let models = match provider {
        Provider::Antigravity { path, .. } => {
            return antigravity::catalog(trusted(&path, "Antigravity CLI")?)
        }
        Provider::Claude { path, .. } => return claude::probe(trusted(&path, "Claude Code")?),
        Provider::Codex { path, .. } => {
            return codex_probe(trusted(&path, "Codex CLI")?, Duration::from_secs(12), false)
        }
        Provider::CodeBuddy { path, .. } => {
            return codebuddy::probe(trusted(&path, "CodeBuddy CLI")?)
        }
        Provider::OpenAI { base, .. } => api::models(Some(&base))?,
        Provider::Ollama { .. } => api::models(None)?,
    };
    Ok(Probe {
        efforts: Default::default(),
        limits: vec![],
        status: if models.is_empty() {
            "已连接，未列出模型"
        } else {
            "已连接"
        }
        .into(),
        version: String::new(),
        models,
    })
}

fn codex_probe(path: &Path, deadline: Duration, models_only: bool) -> Result<Probe, String> {
    let tmp = tempfile::tempdir().map_err(|_| "无法创建临时目录。")?;
    let mut command = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .arg("app-server")
        .current_dir(tmp.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "无法启动 Codex。")?;
    let mut stdin = child.stdin.take().expect("piped stdin");
    let stdout = child.stdout.take().expect("piped stdout");
    let (tx, rx) = sync_channel(8);
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            let mut line = String::new();
            if !matches!(
                reader.by_ref().take(1_048_577).read_line(&mut line),
                Ok(1..=1_048_576)
            ) {
                break;
            }
            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                if v.get("id").is_some() && tx.send(v).is_err() {
                    break;
                }
            }
        }
    });
    let until = Instant::now() + deadline;
    let result = (|| {
        let mut send = |msg: Value| writeln!(stdin, "{msg}").map_err(|_| "Codex 连接中断。");
        let receive = |id: u64| -> Result<Value, String> {
            loop {
                let response = rx
                    .recv_timeout(until.saturating_duration_since(Instant::now()))
                    .map_err(|_| "Codex 响应超时或版本不兼容。")?;
                if response["id"] == id {
                    return response
                        .get("result")
                        .cloned()
                        .ok_or_else(|| "Codex 检测失败，请检查版本和登录。".into());
                }
            }
        };
        send(
            json!({"method":"initialize","id":1,"params":{"clientInfo":{"name":"umi","title":"umi","version":env!("CARGO_PKG_VERSION")}}}),
        )?;
        let init = receive(1)?;
        let version = init["userAgent"]
            .as_str()
            .unwrap_or_default()
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .split('/')
            .next_back()
            .unwrap_or_default()
            .to_string();
        send(json!({"method":"initialized","params":{}}))?;
        let account = if models_only {
            Value::Null
        } else {
            send(json!({"method":"account/read","id":2,"params":{"refreshToken":false}}))?;
            receive(2)?
        };
        let logged_in = account["account"].is_object();
        let status = if models_only {
            ""
        } else if logged_in {
            "已登录"
        } else if account["requiresOpenaiAuth"] == false {
            "无需登录"
        } else {
            "未登录，请先在终端运行 codex login"
        };
        let mut models = Vec::new();
        let mut efforts = std::collections::BTreeMap::new();
        let mut cursor = Value::Null;
        for id in 3..13 {
            send(
                json!({"method":"model/list","id":id,"params":{"limit":100,"includeHidden":false,"cursor":cursor}}),
            )?;
            let page = receive(id)?;
            for item in page["data"].as_array().ok_or("模型列表格式无效。")? {
                if let Some(name) = item["model"].as_str().or(item["id"].as_str()) {
                    if model_name(name).is_ok() && !models.iter().any(|x| x == name) {
                        let levels: Vec<Effort> = item["supportedReasoningEfforts"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .take(16)
                            .filter_map(|level| {
                                serde_json::from_value(level["reasoningEffort"].clone()).ok()
                            })
                            .collect();
                        if item["isDefault"] == true {
                            efforts.insert(String::new(), levels.clone());
                        }
                        efforts.insert(name.to_owned(), levels);
                        models.push(name.to_owned())
                    }
                }
            }
            cursor = page["nextCursor"].clone();
            if cursor.as_str().unwrap_or_default().is_empty() {
                break;
            }
        }
        // Older or API-key-only clients may not implement this optional endpoint.
        let limits = if logged_in
            && send(json!({"method":"account/rateLimits/read","id":13,"params":{}})).is_ok()
        {
            receive(13).map(|v| limits(&v)).unwrap_or_default()
        } else {
            vec![]
        };
        Ok(Probe {
            efforts,
            limits,
            version,
            status: status.into(),
            models,
        })
    })();
    drop(stdin);
    let _ = child.kill();
    let _ = child.wait();
    result
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    fn fake(script: &str) -> Result<Probe, String> {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("probe");
        fs::write(&path, format!("#!/bin/sh\n{script}")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        codex_probe(&path, Duration::from_millis(700), false)
    }
    #[test]
    fn paging_without_exposing_account() {
        let p = fake(
            r#"read -r a
echo '{"id":1,"result":{"userAgent":"codex/2.0 internal"}}'
read -r b
read -r c
echo '{"id":2,"result":{"account":{"name":"private"}}}'
read -r d
echo '{"id":3,"result":{"data":[{"model":"one","isDefault":true,"supportedReasoningEfforts":[{"reasoningEffort":"low"},{"reasoningEffort":"unknown"}]}],"nextCursor":"second"}}'
read -r e
echo "$e" | grep -q second || exit 1
echo '{"id":4,"result":{"data":[{"model":"two"}]}}'"#,
        )
        .unwrap();
        assert_eq!(p.version, "2.0");
        assert_eq!(p.status, "已登录");
        assert_eq!(p.models, ["one", "two"]);
        assert_eq!(p.efforts["one"], [Effort::Low]);
        assert_eq!(p.efforts[""], p.efforts["one"]);
        assert!(!json!(p).to_string().contains("private"));
    }
    #[test]
    fn quota_does_not_expose_account() {
        let v = json!({"rateLimits":{"primary":{"usedPercent":2}},"rateLimitsByLimitId":{"codex":{"primary":{"usedPercent":25,"windowDurationMins":300,"resetsAt":1800000000},"secondary":{"usedPercent":101},"account":"private"}}});
        let rows = limits(&v);
        assert_eq!(rows[0].remaining, 75);
        assert_eq!(rows.len(), 1);
        let full =
            limits(&json!({"rateLimits":{"primary":{"usedPercent":100,"resetsAt":u64::MAX}}}));
        assert_eq!(full[0].remaining, 0);
        assert!(full[0].reset.is_none());
        assert!(!json!(rows).to_string().contains("private"));
        assert!(limits(&json!({})).is_empty())
    }
    #[test]
    fn timeout() {
        assert!(fake("read a; read b").is_err())
    }
}
