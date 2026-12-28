//! The user names a worker or opts that worker into routing. A worker sees one task only.
//! The second provider receives the task, never umi's chat history or global preferences.
use crate::{db::Draft, provider::Provider};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Worker {
    pub(crate) name: String,
    pub(crate) prompt: String,
    pub(crate) provider: Provider,
    pub(crate) enabled: bool,
    #[serde(default)]
    pub(crate) automatic: bool,
    #[serde(default)]
    pub(crate) resume: bool,
}
type Answer = Result<String, String>;
fn mentioned(text: &str, name: &str) -> bool {
    let tag = format!("@{name}");
    text.lines()
        .filter(|l| !l.trim_start().starts_with('>'))
        .any(|line| {
            line.match_indices(&tag).any(|(i, _)| {
                let boundary = |c: char| !c.is_alphanumeric() && !matches!(c, '_' | '-');
                line[..i].chars().next_back().is_none_or(boundary)
                    && line[i + tag.len()..].chars().next().is_none_or(boundary)
            })
        })
}

// Automatic routing needs both a configured worker and a current request for
// writing. A quoted mention, a status check or a command to send is insufficient.
fn text_work(request: &str) -> bool {
    let lower = request.to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| lower.contains(k));
    !has(&[
        "帮我发送",
        "帮我发给",
        "直接发送",
        "直接发给",
        "代发",
        "代我提交",
        "自动发布",
        "send it",
        "send this",
        "send the",
        "send an",
        "发邮件",
        "发送邮件",
        "发消息",
        "代我发",
        "post it",
        "publish it",
        "do not",
        "don't",
        "不要",
        "别让",
    ]) && has(&[
        "写",
        "整理",
        "起草",
        "提纲",
        "润色",
        "改稿",
        "归纳",
        "总结",
        "汇总",
        "梳理",
        "翻译",
        "校对",
        "审阅",
        "分析",
        "生成",
        "提炼",
        "拟一份",
        "列出",
        "制作",
        "拟稿",
        "概括",
        "改写",
        "对比",
        "draft",
        "write",
        "summar",
        "outline",
        "translate",
        "polish",
        "analy",
        "review",
        "revise",
        "prepare",
        "compose",
        "edit ",
        "compare",
        "organize",
    ])
}

// Old providers put the entire deliverable in reply. Do not echo that
// body back into the chat when there is no separate summary.
pub(crate) fn deliverable(data: &Value) -> (&str, Option<&str>) {
    let reply = data["reply"].as_str().unwrap_or_default().trim();
    match data["report"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(body) => (body, (!reply.is_empty()).then_some(reply)),
        None => (reply, None),
    }
}
pub fn route(
    context: &Value,
    main: Provider,
    workers: Vec<Worker>,
    mut call: impl FnMut(Provider, &Value) -> Answer,
) -> Result<(String, Option<Draft>), String> {
    let mut request = context.clone();
    let input = context["input"].as_str().unwrap_or_default();
    let instruction = crate::context::instruction(input);
    let mut allowed = workers
        .into_iter()
        .filter(|w| {
            w.enabled
                && !w.name.trim().is_empty()
                && w.name.chars().count() <= 32
                && !w.prompt.trim().is_empty()
                && w.prompt.chars().count() <= 1000
        })
        .collect::<Vec<_>>();
    let named = allowed.iter().any(|w| mentioned(&instruction, &w.name));
    allowed.retain(|w| {
        if named {
            mentioned(&instruction, &w.name)
        } else {
            w.automatic && !instruction.contains('@')
        }
    });
    let work = allowed.iter().fold(instruction.clone(), |text, w| {
        text.replace(&format!("@{}", w.name), "")
    });
    if crate::db::hesitant(&instruction) || !text_work(&work) {
        allowed.clear()
    }
    if named && allowed.len() > 1 {
        return Err("请一次只指定一位 Agent。".into());
    }
    if allowed.len() == 1 {
        request["nominee"] = json!(allowed[0].name);
    }
    if !allowed.is_empty() {
        request["agents"] = json!(allowed
            .iter()
            .map(|w| json!({"name":w.name,"role":w.prompt.chars().take(180).collect::<String>()}))
            .collect::<Vec<_>>())
    }
    let answer = call(main, &request)?;
    let json: Value = serde_json::from_str(&answer).unwrap_or_default();
    if json["action"] != "delegate" {
        return Ok((answer, None));
    }
    if !crate::db::valid_delegation(&answer) {
        return Err("分派请求格式无效，未发送。".into());
    }
    let chosen = json["agent"].as_str().unwrap_or_default();
    if !chosen.is_empty() {
        allowed.retain(|w| w.name == chosen)
    }
    if allowed.len() != 1 {
        return Err("没有唯一且已授权的 Agent，未发送。".into());
    }
    let scope = context["scope"].as_i64();
    let target = json["task"].as_i64().filter(|id| *id > 0).or(scope);
    let mut tasks = vec![];
    if let Some(id) = target {
        if scope.is_some_and(|key| key != id) {
            return Err("事项范围已改变。".into());
        }
        let t = context["tasks"]
            .as_array()
            .and_then(|v| {
                v.iter()
                    .find(|t| t["id"] == id && t["archived"] == false && t["status"] != "done")
            })
            .ok_or("没有可委派的事项。")?;
        if scope.is_none()
            && !t["title"]
                .as_str()
                .is_some_and(|title| instruction.to_lowercase().contains(&title.to_lowercase()))
        {
            return Err("请先确认委派事项。".into());
        }
        tasks.push(t);
    } else if context["mode"] != "chat"
        || json["title"].as_str().is_none_or(|s| s.trim().is_empty())
    {
        return Err("请先确认委派事项。".into());
    }
    let worker = allowed.remove(0);
    let source = format!("{} · {}", worker.name, worker.provider.label());
    // The main provider can read an explicit attachment. Only forward it
    // when the user also selected both its task and a named recipient.
    let input = if named && scope.is_some() {
        input
    } else {
        &instruction
    };
    let scoped = json!({"mode":"worker","scope":target,"input":input,"resume":worker.resume,"instructions":worker.prompt,"tasks":tasks,"localTime":context["localTime"]});
    let output = call(worker.provider, &scoped)?;
    let data: Value = serde_json::from_str(&output).map_err(|_| "Agent 未返回有效资料。")?;
    if data["action"] != "none" {
        return Err("协作 Agent 只能提供文本资料。".into());
    }
    let (body, summary) = deliverable(&data);
    let title = data["title"]
        .as_str()
        .filter(|t| !t.trim().is_empty())
        .unwrap_or("事项整理")
        .to_owned();
    Ok((
        answer,
        Some(Draft {
            title,
            summary: summary.map(str::to_owned),
            body: body.to_owned(),
            source,
        }),
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_user_can_name_worker() {
        assert!(mentioned("@研究员 帮我分析", "研究员"));
        assert!(!mentioned("> @研究员 帮我分析\n\n收到", "研究员"));
        assert!(!mentioned("user@example.com", "example"));
        assert!(!mentioned("@研究员二号", "研究员"));
    }
}
