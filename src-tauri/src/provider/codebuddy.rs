use super::print::run;
use super::*;
use std::sync::atomic::{AtomicU8, Ordering};
static LAST: AtomicU8 = AtomicU8::new(0);
pub(super) fn availability() -> &'static str {
    match LAST.load(Ordering::Relaxed) {
        1 => "上次调用成功",
        2 => "上次调用时额度已用尽",
        3 => "上次调用时服务限流",
        _ => "使用本机登录",
    }
}
fn model_choices(help: &str) -> Vec<String> {
    let Some(list) = help
        .lines()
        .find(|line| line.trim_start().starts_with("--model "))
        .and_then(|line| line.split_once("Currently supported: ("))
        .and_then(|(_, s)| s.split_once(')'))
    else {
        return vec![];
    };
    list.0
        .split(',')
        .map(str::trim)
        .filter(|s| model_name(s).is_ok() && !s.contains(char::is_whitespace))
        .take(200)
        .map(String::from)
        .collect()
}

// The npm distribution ships an offline catalog. Only read the model IDs
// adjacent to the resolved CLI. No account/config file or model request.
fn bundled_models(path: &Path) -> Option<Vec<String>> {
    let binary = path.canonicalize().ok()?;
    let dir = binary.parent()?;
    if dir.file_name()? != "bin" {
        return None;
    }
    let root = dir.parent()?;
    if root.file_name()? != "codebuddy-code" {
        return None;
    }
    let file = root.join("product.json");
    let info = fs::symlink_metadata(&file).ok()?;
    if !info.is_file() || info.len() > 4_194_304 {
        return None;
    }
    let data: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    let mut models = Vec::new();
    for model in data["models"].as_array()?.iter().take(200) {
        if let Some(id) = model["id"]
            .as_str()
            .filter(|s| model_name(s).is_ok() && !s.contains(char::is_whitespace))
        {
            if !models.iter().any(|m| m == id) {
                models.push(id.to_owned())
            }
        }
    }
    (!models.is_empty()).then_some(models)
}
pub(super) fn catalog(path: &Path) -> Result<Probe, String> {
    if let Some(models) = bundled_models(path) {
        return Ok(Probe {
            efforts: Default::default(),
            limits: vec![],
            version: String::new(),
            status: "安装包候选".into(),
            models,
        });
    }
    help_probe(path, Duration::from_secs(8))
}
pub(super) fn probe(path: &Path) -> Result<Probe, String> {
    help_probe(path, Duration::from_secs(60))
}
fn help_probe(path: &Path, timeout: Duration) -> Result<Probe, String> {
    let help = run(path, &["--help"], String::new(), timeout)?;
    if ![
        "--tools",
        "--strict-mcp-config",
        "--setting-sources",
        "--system-prompt",
        "--max-turns",
        "--print",
    ]
    .iter()
    .all(|flag| help.contains(flag))
    {
        return Err("当前 CodeBuddy 版本缺少所需的调用参数。".into());
    }
    Ok(Probe {
        efforts: Default::default(),
        limits: vec![],
        version: String::new(),
        status: "支持受限调用，未验证登录".into(),
        models: model_choices(&help),
    })
}
pub(super) fn infer(
    path: &Path,
    req: &Request,
    model: Option<&str>,
    effort: Option<Effort>,
    usage: &mut Usage,
) -> Result<String, String> {
    let result = invoke(path, req, model, effort, usage);
    LAST.store(
        match &result {
            Ok(_) => 1,
            Err(e) if e.contains("额度已用尽") => 2,
            Err(e) if e.contains("限流") => 3,
            _ => 0,
        },
        Ordering::Relaxed,
    );
    result
}
fn invoke(
    path: &Path,
    req: &Request,
    model: Option<&str>,
    effort: Option<Effort>,
    usage: &mut Usage,
) -> Result<String, String> {
    let mut args = vec![
        "--print",
        "--output-format",
        "json",
        "--tools",
        "",
        "--strict-mcp-config",
        "--mcp-config",
        r#"{"mcpServers":{}}"#,
        "--setting-sources",
        "project",
        "--max-turns",
        "1",
        "--system-prompt",
        &req.system,
    ];
    if let Some(level) = effort {
        args.extend(["--effort", level.key()]);
    }
    if let Some(m) = model.filter(|x| !x.is_empty()) {
        args.extend(["--model", model_name(m)?])
    }
    let raw = run(path, &args, req.input.clone(), DEADLINE)?;
    parse_result(&raw, usage)
}

// Current builds emit an event array. Older versions returned a single result.
// Ignore intermediate messages even when the last request fails.
fn parse_result(raw: &str, usage: &mut Usage) -> Result<String, String> {
    let response: Value =
        serde_json::from_str(raw.trim()).map_err(|_| "CodeBuddy 输出格式不兼容。")?;
    let data = match &response {
        Value::Array(events) => events
            .last()
            .filter(|e| e["type"] == "result")
            .ok_or("CodeBuddy 未返回文本。")?,
        _ => &response,
    };
    *usage = Usage::cli(data);
    if data["is_error"] == true
        || data["isError"] == true
        || data["subtype"].as_str().is_some_and(|s| s != "success")
    {
        return Err("CodeBuddy 调用失败，请检查登录和模型配置。".into());
    }
    data["result"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "CodeBuddy 未返回文本。".into())
}

#[test]
fn reads_final_result_only() {
    let read = |s: &str| parse_result(s, &mut Usage::default());
    assert_eq!(read(r#"[{"role":"user","content":"private"},{"type":"result","subtype":"success","result":"done"}]"#).unwrap(),"done");
    assert!(read(r#"[{"type":"message","result":"not final"}]"#).is_err());
    assert!(read(r#"[{"type":"result","is_error":true,"result":"partial"}]"#).is_err());
    assert!(read("[]").is_err());
}

#[cfg(all(test, unix))]
#[test]
fn restricted_print_mode() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("cli");
    fs::write(&path,r#"#!/bin/sh
test "$1" = --print && test "$4" = --tools && test -z "$5" && test "$6" = --strict-mcp-config || exit 3
echo "$*" | grep -Fq -- '--effort medium' || exit 4
cat | grep -q 'fixture' || exit 2
echo '{"result":"structured result","is_error":false}'
"#).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(
        infer(
            &path,
            &Request::new(&json!({"input":"fixture"})),
            Some("test"),
            Some(Effort::Medium),
            &mut Usage::default()
        )
        .unwrap(),
        "structured result"
    );
}

#[test]
fn cli_help_only_exposes_chat_choices() {
    assert_eq!(model_choices("  --model <model> Currently supported: (aa-1, bb.2, --other)\n --image-to-image-model <model> Currently supported: (image)"),vec!["aa-1","bb.2"]);
    assert!(model_choices("--model <model> Unknown format").is_empty());
}

#[test]
fn offline_catalog_ignores_invalid_and_duplicate_model_ids() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("codebuddy-code");
    fs::create_dir_all(root.join("bin")).unwrap();
    let cli = root.join("bin/codebuddy");
    fs::write(&cli, "").unwrap();
    fs::write(
        root.join("product.json"),
        r#"{"models":[{"id":"good"},{"id":"--bad"},{"id":"good"},{"name":"missing"}]}"#,
    )
    .unwrap();
    assert_eq!(bundled_models(&cli).unwrap(), vec!["good"]);
}
