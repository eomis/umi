use super::print::run;
use super::*;

pub(super) fn aliases() -> Vec<String> {
    ["sonnet", "opus", "haiku"]
        .into_iter()
        .map(String::from)
        .collect()
}
pub(super) fn probe(path: &Path) -> Result<Probe, String> {
    let version = run(path, &["--version"], String::new(), Duration::from_secs(15))?;
    let status = run(
        path,
        &["auth", "status", "--json"],
        String::new(),
        Duration::from_secs(20),
    )
    .ok()
    .and_then(|x| serde_json::from_str::<Value>(&x).ok());
    let state = if status.is_some_and(|s| s["loggedIn"] == true) {
        "已登录"
    } else {
        "未确认登录，请在终端运行 claude auth login"
    };
    Ok(Probe {
        efforts: Default::default(),
        limits: vec![],
        version: version.trim().to_owned(),
        status: state.into(),
        models: aliases(),
    })
}
pub(super) fn infer(
    path: &Path,
    req: &Request,
    model: Option<&str>,
    effort: Option<Effort>,
    usage: &mut Usage,
) -> Result<String, String> {
    let schema = req.schema.to_string();
    let mut args = vec![
        "--print",
        "--output-format",
        "json",
        "--tools",
        "",
        "--strict-mcp-config",
        "--mcp-config",
        r#"{"mcpServers":{}}"#,
        "--disable-slash-commands",
        "--no-session-persistence",
        "--setting-sources",
        "project",
        "--system-prompt",
        &req.system,
        "--json-schema",
        &schema,
    ];
    if let Some(level) = effort {
        args.extend(["--effort", level.key()]);
    }
    if let Some(m) = model.filter(|x| !x.is_empty()) {
        args.extend(["--model", model_name(m)?])
    }
    let raw = run(path, &args, req.input.clone(), DEADLINE).map_err(|e| match e.as_str() {
        "本机 CLI 未按时完成，输入已保留。"
        | "服务暂时限流，请稍后重试。"
        | "本机 CLI 尚未登录，请先完成登录。"
        | "当前模型额度已用尽，请切换模型或等待额度恢复。" => e,
        _ => "Claude Code 调用失败，请检查 claude auth status 和模型配置。".into(),
    })?;
    parse(&raw, usage)
}
fn parse(raw: &str, usage: &mut Usage) -> Result<String, String> {
    let data: Value = serde_json::from_str(raw.trim()).map_err(|_| "Claude Code 输出格式无效。")?;
    *usage = Usage::cli(&data);
    if data["is_error"] == true {
        return Err("Claude Code 未返回有效结果。".into());
    }
    if data["structured_output"].is_object() {
        return Ok(data["structured_output"].to_string());
    }
    data["result"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "未收到 Claude Code 输出。".into())
}
#[test]
fn envelope() {
    assert_eq!(
        parse(
            r#"{"structured_output":{"action":"none"},"result":""}"#,
            &mut Usage::default()
        )
        .unwrap(),
        r#"{"action":"none"}"#
    );
    assert!(parse(
        r#"{"is_error":true,"result":"oops"}"#,
        &mut Usage::default()
    )
    .is_err());
}
