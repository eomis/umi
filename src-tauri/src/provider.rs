//! Only user-selected, allowlisted providers can be invoked. Discovery never executes a file.
mod antigravity;
mod api;
pub mod diagnostics;
use diagnostics::Usage;
mod claude;
mod codebuddy;
mod print;
mod probe;
use crate::harness::Request;
pub use api::{delete_key, save_key};
pub use probe::{catalog, probe, Probe};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
const DEADLINE: Duration = Duration::from_secs(120);
#[derive(Debug, Serialize)]
pub struct Tool {
    pub name: String,
    pub path: String,
    pub supported: bool,
    pub detected: bool,
    pub detail: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    None,
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
    Ultra,
    Persistent,
}

impl Effort {
    fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Minimal => "minimal",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
            Self::Ultra => "ultra",
            Self::Persistent => "persistent",
        }
    }
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Provider {
    Antigravity {
        #[serde(skip_serializing_if = "Option::is_none")]
        effort: Option<Effort>,
        path: String,
        model: Option<String>,
    },
    #[serde(rename = "codebuddy")]
    CodeBuddy {
        #[serde(skip_serializing_if = "Option::is_none")]
        effort: Option<Effort>,
        path: String,
        model: Option<String>,
    },
    Claude {
        #[serde(skip_serializing_if = "Option::is_none")]
        effort: Option<Effort>,
        path: String,
        model: Option<String>,
    },
    Codex {
        #[serde(skip_serializing_if = "Option::is_none")]
        effort: Option<Effort>,
        path: String,
        model: Option<String>,
    },
    #[serde(rename = "openai")]
    OpenAI {
        #[serde(skip_serializing_if = "Option::is_none")]
        effort: Option<Effort>,
        base: String,
        model: String,
    },
    Ollama {
        model: String,
    },
}

impl Provider {
    pub fn label(&self) -> String {
        match self {
            Self::Antigravity { model, .. } => format!(
                "Antigravity CLI · {}",
                model
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("默认模型")
            ),
            Self::CodeBuddy { model, .. } => format!(
                "CodeBuddy CLI · {}",
                model
                    .as_deref()
                    .filter(|m| !m.is_empty())
                    .unwrap_or("默认模型")
            ),
            Self::Claude { model, .. } => format!(
                "Claude Code · {}",
                model
                    .as_deref()
                    .filter(|m| !m.is_empty())
                    .unwrap_or("默认模型")
            ),
            Self::Codex { model, .. } => format!(
                "Codex CLI · {}",
                model
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("默认模型")
            ),
            Self::Ollama { model } => format!("Ollama · {model}"),
            Self::OpenAI { model, .. } => format!("兼容 API · {model}"),
        }
    }
}
fn directories() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(target_os = "macos")]
    dirs.extend(
        [
            "/Applications/ChatGPT.app/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS",
            "/opt/homebrew/bin",
            "/usr/local/bin",
        ]
        .map(PathBuf::from),
    );
    let home = env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    if let Some(home) = home {
        let root = PathBuf::from(home);
        dirs.push(root.join(".local/bin"));
        dirs.push(root.join("AppData/Roaming/npm"));
        let mut versions = fs::read_dir(root.join(".nvm/versions/node"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path().join("bin"))
            .collect::<Vec<_>>();
        versions.sort();
        dirs.extend(versions.into_iter().rev());
    }
    if let Some(path) = env::var_os("PATH") {
        dirs.extend(env::split_paths(&path).filter(|d| d.is_absolute()))
    }
    dirs
}
fn executable(path: &Path) -> bool {
    let Ok(info) = path.metadata() else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if info.permissions().mode() & 0o111 == 0 {
            return false;
        }
    }
    info.is_file()
}
fn find(dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    let extensions: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    for ext in extensions {
        for base in dirs {
            if !base.is_absolute() {
                continue;
            }
            let file = base.join(format!("{name}{ext}"));
            if executable(&file) {
                return Some(file);
            }
        }
    }
    None
}
pub fn discover() -> Vec<Tool> {
    let dirs = directories();
    [
        ("codex", "Codex CLI"),
        ("claude", "Claude Code"),
        ("codebuddy", "CodeBuddy CLI"),
        ("agy", "Antigravity CLI"),
        ("gemini", "Gemini CLI"),
    ]
    .into_iter()
    .map(|(bin, name)| {
        let Some(file) = find(&dirs, bin) else {
            return Tool {
                name: name.into(),
                path: String::new(),
                supported: false,
                detected: false,
                detail: "未在本机找到".into(),
            };
        };
        let supported = matches!(bin, "codex" | "codebuddy" | "claude" | "agy")
            && (!cfg!(windows) || file.extension().is_some_and(|x| x == "exe"));
        Tool {
            name: name.into(),
            path: file.to_string_lossy().into_owned(),
            supported,
            detected: true,
            detail: if supported && bin == "codebuddy" {
                codebuddy::availability()
            } else if supported && bin == "agy" {
                "使用本机登录"
            } else if supported && bin == "claude" {
                "Anthropic · 使用本机登录"
            } else if supported {
                "可检测登录状态和模型"
            } else {
                "仅发现，尚未开放调用"
            }
            .into(),
        }
    })
    .collect()
}
fn trusted<'a>(path: &'a str, name: &str) -> Result<&'a Path, String> {
    if !discover()
        .iter()
        .any(|t| t.supported && t.path == path && t.name == name)
    {
        return Err("工具路径已改变，请重新选择。".into());
    }
    Ok(Path::new(path))
}
fn model_name(model: &str) -> Result<&str, String> {
    if model.trim().is_empty()
        || model.starts_with('-')
        || model.trim() != model
        || model.len() > 150
        || model.chars().any(char::is_control)
    {
        return Err("请检查模型名。".into());
    }
    Ok(model)
}
pub fn answer(provider: Provider, request: &Request) -> Result<String, String> {
    diagnostics::record(provider, |provider, usage| match provider {
        Provider::Antigravity {
            path,
            model,
            effort,
        } => antigravity::infer(
            trusted(&path, "Antigravity CLI")?,
            request,
            model.as_deref(),
            effort,
            usage,
        ),
        Provider::Claude {
            path,
            model,
            effort,
        } => claude::infer(
            trusted(&path, "Claude Code")?,
            request,
            model.as_deref(),
            effort,
            usage,
        ),
        Provider::Codex {
            path,
            model,
            effort,
        } => codex(
            trusted(&path, "Codex CLI")?,
            request,
            model.as_deref(),
            effort,
        ),
        Provider::CodeBuddy {
            path,
            model,
            effort,
        } => codebuddy::infer(
            trusted(&path, "CodeBuddy CLI")?,
            request,
            model.as_deref(),
            effort,
            usage,
        ),
        Provider::Ollama { model } => ollama(model_name(&model)?, request, 11434, usage),
        Provider::OpenAI {
            base,
            model,
            effort,
        } => api::completion(&base, model_name(&model)?, request, effort, usage),
    })
}
fn ollama(model: &str, request: &Request, port: u16, usage: &mut Usage) -> Result<String, String> {
    let chat = request.messages();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(DEADLINE))
        .build()
        .into();
    let mut res = agent
        .post(format!("http://127.0.0.1:{port}/api/chat"))
        .send_json(json!({"model":model,"messages":chat,"format":request.schema,"stream":false}))
        .map_err(|e| match e {
            ureq::Error::Timeout(_) => api::TIMEOUT,
            _ => "无法连接本机 Ollama，请确认服务已启动且安装了该模型。",
        })?;
    let data: Value = res
        .body_mut()
        .with_config()
        .limit(1024 * 1024)
        .read_json()
        .map_err(|_| "模型响应格式无效。")?;
    *usage = Usage::ollama(&data);
    data["message"]["content"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| "没有收到模型回复。".into())
}
const ARGS: &[&str] = &[
    "exec",
    "--ephemeral",
    "--skip-git-repo-check",
    "--ignore-user-config",
    "--ignore-rules",
    "--sandbox",
    "read-only",
    "--disable",
    "shell_tool",
    "--disable",
    "unified_exec",
    "--disable",
    "apps",
    "--no-subagents",
    "--no-read-memories",
    "--web-search",
    "disabled",
    "--color",
    "never",
    "--output-last-message",
    "answer.txt",
    "--output-schema",
    "plan.json",
];
fn codex(
    path: &Path,
    request: &Request,
    model: Option<&str>,
    effort: Option<Effort>,
) -> Result<String, String> {
    let tmp = tempfile::tempdir().map_err(|_| "无法创建对话临时目录。")?;
    let mut command = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    fs::write(tmp.path().join("plan.json"), request.schema.to_string())
        .map_err(|_| "无法保存响应格式。")?;
    command.args(ARGS);
    if let Some(level) = effort {
        command
            .arg("-c")
            .arg(format!("model_reasoning_effort=\"{}\"", level.key()));
    }
    if let Some(model) = model.filter(|m| !m.is_empty()) {
        command.arg("--model").arg(model_name(model)?);
    }
    let mut child = command
        .arg("-")
        .current_dir(tmp.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "无法启动 Codex，请检查安装位置。")?;
    let mut input = child.stdin.take().expect("piped stdin");
    let content = format!("{}\n{}", request.system, request.input);
    let writer = std::thread::spawn(move || input.write_all(content.as_bytes()));
    let start = Instant::now();
    let result = loop {
        match child.try_wait() {
            Ok(Some(code)) => break code.success(),
            Ok(None) if start.elapsed() < DEADLINE => std::thread::sleep(Duration::from_millis(80)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Codex 超时或进程异常。原文已保留。".into());
            }
        }
    };
    if !result || !matches!(writer.join(), Ok(Ok(()))) {
        return Err("Codex 未返回结果，请检查登录状态和 CLI 参数兼容性。原文已保留。".into());
    }
    let out = tmp.path().join("answer.txt");
    if !out
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() < 1_000_000)
    {
        return Err("Codex 输出无效。".into());
    }
    fs::read_to_string(out).map_err(|_| "无法读取 Codex 的回复。".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_unregistered_path() {
        assert!(answer(
            Provider::Codex {
                effort: None,
                path: "untrusted".into(),
                model: None
            },
            &Request::new(&json!({}))
        )
        .is_err());
        assert!(find(&[PathBuf::from(".")], "codex").is_none());
    }
    #[test]
    fn discover_does_not_run() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp
            .path()
            .join(if cfg!(windows) { "codex.exe" } else { "codex" });
        fs::copy(env::current_exe().unwrap(), &file).unwrap();
        assert_eq!(find(&[tmp.path().into()], "codex"), Some(file))
    }
    #[test]
    fn default_effort_preserves_saved_provider_and_job_binding() {
        let saved = r#"{"type":"codex","path":"/test","model":null}"#;
        let p: Provider = serde_json::from_str(saved).unwrap();
        assert_eq!(serde_json::to_string(&p).unwrap(), saved);
        assert!(serde_json::from_str::<Provider>(
            r#"{"type":"codex","path":"/test","effort":"invalid"}"#
        )
        .is_err());
    }
    #[test]
    fn refuses_unknown_provider() {
        assert!(serde_json::from_str::<Provider>(r#"{"type":"shell","command":"x"}"#).is_err())
    }
    #[cfg(unix)]
    #[test]
    fn cli_round_trip_without_account() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("mock");
        fs::write(
            &file,
            "#!/bin/sh\nprintf '%s' \"$*\" | grep -Fq 'model_reasoning_effort=\"high\"' || exit 2\ncat >/dev/null\nprintf 'mock reply'  > answer.txt\n",
        )
        .unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(
            codex(
                &file,
                &Request::new(&json!({"content":"test"})),
                None,
                Some(Effort::High)
            )
            .unwrap(),
            "mock reply"
        )
    }
}

#[cfg(test)]
#[path = "ollama_test.rs"]
mod ollama_test;

#[cfg(test)]
#[test]
#[ignore = "Explicit local connection check, sends one synthetic request to the selected CLI"]
fn live_cli() {
    let name = env::var("UMI_CHECK_CLI").unwrap();
    let tool = discover()
        .into_iter()
        .find(|t| t.supported && t.name == name)
        .expect("not discovered");
    let p = match name.as_str() {
        "Antigravity CLI" => Provider::Antigravity {
            effort: None,
            path: tool.path,
            model: None,
        },
        "Codex CLI" => Provider::Codex {
            effort: None,
            path: tool.path,
            model: None,
        },
        "CodeBuddy CLI" => Provider::CodeBuddy {
            effort: None,
            path: tool.path,
            model: None,
        },
        "Claude Code" => Provider::Claude {
            effort: None,
            path: tool.path,
            model: None,
        },
        _ => unreachable!(),
    };
    if let Ok(report) = probe(p.clone()) {
        println!(
            "{}: {}, models={}",
            name,
            report.status,
            report.models.len()
        );
    }
    let raw=answer(p,&Request::new(&json!({"mode":"chat","input":"这是连接测试，请仅回复 UMI_OK，action 为 none。","learning":false,"tasks":[],"chat":[]}))).unwrap();
    let result: Value = serde_json::from_str(&raw).expect("invalid JSON");
    assert!(
        result["action"] == "none"
            && result["reply"]
                .as_str()
                .is_some_and(|s| s.contains("UMI_OK"))
    );
}

#[cfg(test)]
#[test]
#[ignore = "Uses the local Codex account, no inference"]
fn live_limits() {
    let tool = discover()
        .into_iter()
        .find(|t| t.supported && t.name == "Codex CLI")
        .unwrap();
    let r = probe(Provider::Codex {
        effort: None,
        path: tool.path,
        model: None,
    })
    .unwrap();
    println!("Returned {} quota windows", r.limits.len());
    assert!(!r.limits.is_empty());
}

#[test]
#[ignore = "Read installed CLI model catalogs without inference"]
fn live_model_catalogs() {
    let mut checked = 0;
    for tool in discover().into_iter().filter(|t| t.supported) {
        let path = tool.path;
        let p = match tool.name.as_str() {
            "Antigravity CLI" => Provider::Antigravity {
                effort: None,
                path,
                model: None,
            },
            "Codex CLI" => Provider::Codex {
                effort: None,
                path,
                model: None,
            },
            "Claude Code" => Provider::Claude {
                effort: None,
                path,
                model: None,
            },
            "CodeBuddy CLI" => Provider::CodeBuddy {
                effort: None,
                path,
                model: None,
            },
            _ => continue,
        };
        let report = catalog(p).expect("CLI model catalog");
        eprintln!("{}: {} options", tool.name, report.models.len());
        assert!(report.limits.is_empty());
        assert!(!report.models.is_empty());
        checked += 1;
    }
    assert!(checked > 0);
}
