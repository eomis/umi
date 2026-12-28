//! One prompt per process. Never pass user text on the command line or resume
//! another agent's session. Model inference cannot authorize umi tools.
use super::*;

pub(super) fn catalog(path: &Path) -> Result<Probe, String> {
    let raw = print::run(path, &["models"], String::new(), Duration::from_secs(20))?;
    let models = parse_models(&raw);
    if models.is_empty() {
        return Err("模型列表格式无效。".into());
    }
    Ok(Probe {
        efforts: Default::default(),
        models,
        limits: vec![],
        version: String::new(),
        status: "已获取模型列表".into(),
    })
}

fn parse_models(raw: &str) -> Vec<String> {
    let mut models = Vec::new();
    for (id, label) in raw.lines().filter_map(|line| line.split_once('\t')) {
        if model_name(id).is_ok()
            && !id.contains(char::is_whitespace)
            && !label.trim().is_empty()
            && !models.iter().any(|v| v == id)
        {
            models.push(id.to_owned());
            if models.len() == 200 {
                break;
            }
        }
    }
    models
}

const SETTINGS: &str = r#"{"permissions":{"deny":["command(*)","read_file(*)","write_file(*)","mcp(*)","read_url(*)","execute_url(*)","download_url(*)"]}}"#;
pub(super) fn infer(
    path: &Path,
    req: &Request,
    model: Option<&str>,
    effort: Option<Effort>,
    usage: &mut Usage,
) -> Result<String, String> {
    let mut args = vec![
        "--no-server",
        "--sandbox",
        "--disable-slash-commands",
        "--settings",
        SETTINGS,
        "--print-timeout",
        "105s",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
    ];
    if let Some(level) = effort {
        args.extend(["--effort", level.key()]);
    }
    if let Some(m) = model.filter(|m| !m.is_empty()) {
        args.extend(["--model", model_name(m)?]);
    }
    let content=format!("Do not use any tools. Return only one JSON object, without Markdown.\n{}\n\nInput JSON:\n{}",req.system,req.input);
    let input = json!({"event":"user","message":{"content":content}}).to_string() + "\n";
    let raw = print::run(path, &args, input, DEADLINE)?;
    parse(&raw, usage)
}

fn parse(raw: &str, usage: &mut Usage) -> Result<String, String> {
    let invalid = "未收到有效结论。";
    let mut final_result = None;
    for line in raw.lines().filter(|s| !s.trim().is_empty()) {
        let v: Value = serde_json::from_str(line).map_err(|_| invalid)?;
        if v["event"] == "result" {
            if final_result.is_some() || v["result"]["status"] != "SUCCESS" {
                return Err(invalid.into());
            }
            *usage = Usage::cli(&v["result"]);
            let text = v["result"]["response"].as_str().ok_or(invalid)?.trim();
            let text = text
                .strip_prefix("```json")
                .and_then(|s| s.strip_suffix("```"))
                .unwrap_or(text)
                .trim();
            let value: Value = serde_json::from_str(text).map_err(|_| invalid)?;
            if !value.is_object() {
                return Err(invalid.into());
            }
            final_result = Some(text.to_owned());
        }
    }
    final_result.ok_or_else(|| invalid.into())
}

#[test]
fn only_one_completed_response_is_accepted() {
    let ok =
        r#"{"event":"result","result":{"status":"SUCCESS","response":"{\"action\":\"none\"}"}}"#;
    let parse_one = |s: &str| parse(s, &mut Usage::default());
    assert_eq!(
        parse_one(&format!("{{\"event\":\"init\"}}\n{ok}")).unwrap(),
        r#"{"action":"none"}"#
    );
    assert!(parse_one(&format!("{ok}\n{ok}")).is_err());
    assert!(parse_one(&ok.replace("SUCCESS", "ERROR")).is_err());
    assert!(parse_one(&ok.replace("result", "step_update")).is_err());
    assert_eq!(
        parse_models("header\nmodel-a\tName\nmodel-a\tName\n--flag\tBad\n"),
        ["model-a"]
    );
}
