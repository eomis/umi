//! The same selection rules apply to chat and to a task discussion. Keep
//! attribution, pair replies with their inputs, and quote only user evidence.
use super::*;
use crate::context::{continuation, instruction};
use std::cmp::Reverse;

struct Line {
    id: i64,
    body: String,
    time: i64,
    reply_to: Option<i64>,
}

impl Line {
    fn encode(&self) -> Value {
        let role = if self.reply_to.is_some() {
            "assistant"
        } else {
            "user"
        };
        json!({"role":role,"id":self.id,"body":self.body,"time":self.time})
    }
}

fn visible(m: &Message, retired: &HashSet<i64>) -> bool {
    !m.undone
        && !retired.contains(&m.id)
        && !m.run.as_ref().is_some_and(|r| retired.contains(&r.input))
}

pub(super) fn latest_task(w: &Workspace) -> Option<i64> {
    let retired = w.retired.iter().copied().collect();
    for m in w
        .messages
        .iter()
        .rev()
        .skip(1)
        .filter(|m| visible(m, &retired))
        .take(8)
    {
        if m.task.is_some() {
            return m.task;
        }
        if m.role == "user" {
            let text = instruction(&m.body);
            if !continuation(&text)
                && !matches!(
                    text.as_str(),
                    "收到" | "谢谢" | "好" | "好的" | "ok" | "thanks"
                )
            {
                let request = norm(&text);
                let mut named = w.tasks.iter().filter(|t| {
                    !t.archived
                        && t.status != "done"
                        && t.title.chars().count() >= 2
                        && request.contains(&norm(&t.title))
                });
                let first = named.next()?;
                return named.next().is_none().then_some(first.id);
            }
        }
    }
    None
}

// A follow-up can refer to the immediately preceding global report or a
// specific quoted one. Never promote a different task's file into global chat.
fn previous_report<'a>(
    messages: &[Message],
    ctx: &Value,
    w: &'a Workspace,
    retired: &HashSet<i64>,
) -> Option<&'a Document> {
    if !ctx["scope"].is_null() {
        return None;
    }
    let input = ctx["input"].as_str()?;
    let source = if let Some((_, quote)) = input.split_once("\n\n引用资料《消息 #") {
        let (id, _) = quote.split_once(" · umi》\n")?;
        let id = id.parse::<i64>().ok()?;
        messages.iter().find(|m| m.id == id)?
    } else {
        if input.contains("\n\n引用资料《") {
            return None;
        }
        // Treat the latest result as part of the last turn, in any language.
        // Older documents require an explicit reference.
        messages.last()?
    };
    if source.role != "assistant" || source.task.is_some() || !visible(source, retired) {
        return None;
    }
    let doc = source.run.as_ref()?.document?;
    w.docs
        .iter()
        .find(|d| d.id == doc && d.task.is_none() && !d.image)
}
pub(super) fn attach(ctx: &mut Value, w: &Workspace, room: Budget) {
    let retired = w.retired.iter().copied().collect::<HashSet<_>>();
    let scope = ctx["scope"].as_i64();
    let messages = &w.messages[..w.messages.len() - 1];
    let mut room = room;
    if let Some(doc) = previous_report(messages, ctx, w, &retired) {
        let excerpt = room.portion(1, 2).excerpt(&doc.body);
        let draft = json!({"title":doc.title,"body":excerpt,"truncated":excerpt!=doc.body});
        let encoded = draft.to_string();
        if room.fits(&encoded) {
            room = room.minus(&encoded);
            ctx["previousReport"] = draft;
        }
    }
    // A scoped input cannot import a global turn via its reply, or vice versa.
    // An undone or retired reply also removes its source from retrieval.
    let excluded = messages
        .iter()
        .filter_map(|m| {
            let r = m.run.as_ref()?;
            (!visible(m, &retired) || m.task != scope).then_some(r.input)
        })
        .collect::<HashSet<_>>();
    let lines = messages
        .iter()
        .filter(|m| m.task == scope && visible(m, &retired) && !excluded.contains(&m.id))
        .filter(|m| m.role == "user" || m.run.is_some())
        .map(|m| Line {
            id: m.id,
            body: instruction(&m.body),
            time: m.created,
            reply_to: m.run.as_ref().map(|r| r.input),
        })
        .collect();
    let query = instruction(ctx["input"].as_str().unwrap_or_default());
    pack(ctx, "chat", lines, &query, room);
}

// Read only discussion, never another job's instructions, an echoed draft,
// an undone turn or a local reminder. The current comment is already in input.
pub(in crate::db) fn discussion(
    db: &Connection,
    record: &mut Value,
    task: i64,
    exclude: Option<i64>,
    query: &str,
    room: Budget,
) -> Result<()> {
    let mut stmt = db.prepare(
        "SELECT c.id,c.body,c.created,r.comment FROM comments c
         LEFT JOIN receipts r ON r.id=c.receipt
         WHERE c.task=?1 AND c.id IS NOT ?2 AND coalesce(r.undone,0)=0
           AND (c.role='user' OR (r.comment IS NOT NULL AND r.document IS NULL))
           AND NOT EXISTS(SELECT 1 FROM jobs j WHERE j.input=c.id)
           AND NOT EXISTS(SELECT 1 FROM receipts u WHERE u.comment=c.id AND u.undone=1)
         ORDER BY c.id",
    )?;
    let lines = stmt
        .query_map(params![task, exclude], |r| {
            Ok(Line {
                id: r.get(0)?,
                body: instruction(&r.get::<_, String>(1)?),
                time: r.get(2)?,
                reply_to: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    pack(record, "comments", lines, &instruction(query), room);
    Ok(())
}

fn pack(ctx: &mut Value, field: &str, lines: Vec<Line>, query: &str, room: Budget) {
    let mut turns: Vec<Vec<Line>> = Vec::new();
    for line in lines.into_iter().filter(|line| !line.body.is_empty()) {
        if let Some(id) = line.reply_to {
            if let Some(turn) = turns.last_mut().filter(|t| t.len() == 1 && t[0].id == id) {
                turn.push(line);
            }
        } else {
            turns.push(vec![line]);
        }
    }
    let mut remaining = room;
    let mut spans = vec![];
    let mut end = turns.len();
    while end > 0 {
        let turn = &turns[end - 1];
        let mut group = turn.iter().map(Line::encode).collect::<Vec<_>>();
        let mut encoded = json!(group).to_string();
        if !remaining.fits(&encoded) {
            ctx["contextTrimmed"] = json!(true);
            if !spans.is_empty() {
                break;
            }
            for item in &mut group {
                item["body"] = json!(room
                    .portion(1, 2 * turn.len())
                    .excerpt(item["body"].as_str().unwrap_or_default()));
                item["partial"] = json!(true);
            }
            encoded = json!(group).to_string();
            if !remaining.fits(&encoded) {
                break;
            }
        }
        remaining = remaining.minus(&encoded);
        spans.push((group, encoded));
        end -= 1;
    }
    if end > 0 || ctx["contextTrimmed"] == true {
        // Reserve room for evidence only if there actually is a useful hit.
        let mut keys = memory::terms(query);
        if continuation(query) {
            if let Some(user) = turns
                .iter()
                .rev()
                .map(|t| &t[0])
                .find(|u| !continuation(&u.body))
            {
                keys.extend(memory::terms(&user.body));
            }
        }
        // A partially retained last turn may also hold a decision in its middle.
        let limit = end + usize::from(spans.last().is_some_and(|(g, _)| g[0]["partial"] == true));
        let mut hits = vec![];
        for (i, turn) in turns[..limit].iter().enumerate() {
            let text = turn[0].body.to_lowercase();
            let terms = memory::terms(&text);
            let matched = terms.intersection(&keys).collect::<Vec<_>>();
            let correction = [
                "更正",
                "纠正",
                "改为",
                "改成",
                "改用",
                "不再",
                "以此为准",
                "correction",
                "instead",
                "changed to",
            ];
            let decision = [
                "决定",
                "确认",
                "最终",
                "定为",
                "选定",
                "采用",
                "必须",
                "不要",
                "结论",
                "约定",
                "decided",
                "agreed",
                "confirmed",
                "final choice",
                "must ",
            ];
            let cue = correction
                .iter()
                .chain(decision.iter())
                .find_map(|k| text.rfind(k));
            let priority = if matches_any(&text, &correction) {
                2
            } else {
                usize::from(cue.is_some())
            };
            if matched.is_empty()
                && (priority == 0
                    || (field == "chat" && ctx["scope"].is_null() && !continuation(query)))
            {
                continue;
            }
            let anchor = cue
                .or_else(|| matched.first().and_then(|s| text.find(s.as_str())))
                .unwrap_or(0);
            let score = (usize::from(!matched.is_empty()), priority, matched.len(), i);
            hits.push((Reverse(score), text[..anchor].chars().count()));
        }
        hits.sort_unstable();
        let mut left = room.portion(1, 4);
        let mut earlier = vec![];
        let mut seen = HashSet::new();
        for (Reverse((_, priority, _, index)), anchor) in hits {
            let source = &turns[index][0];
            let start = anchor.saturating_sub(100);
            let excerpt = source
                .body
                .chars()
                .skip(start)
                .take(360)
                .collect::<String>();
            if !seen.insert(excerpt.clone()) {
                continue;
            }
            let item = json!({"id":source.id,"time":source.time,"excerpt":excerpt,
                "partial":start>0 || source.body.len()>excerpt.len(),"correction":priority==2});
            let cost = item.to_string();
            if !left.fits(&cost) {
                continue;
            }
            left = left.minus(&cost);
            earlier.push(item);
        }
        if !earlier.is_empty() {
            let mut available = room.minus(&json!(earlier).to_string());
            spans.retain(|(_, encoded)| {
                if !available.fits(encoded) {
                    available = available.portion(0, 1);
                    return false;
                }
                available = available.minus(encoded);
                true
            });
            ctx["earlier"] = Value::Array(earlier);
        }
    }
    ctx[field] = Value::Array(spans.into_iter().rev().flat_map(|(rows, _)| rows).collect());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn oversized_exchange_preserves_boundaries() {
        let value = Budget {
            bytes: 640,
            tokens: 260,
        }
        .excerpt(&format!("起点{}最后一项", "参考".repeat(4000)));
        assert!(
            value.starts_with("起点")
                && value.contains("中间已省略")
                && value.ends_with("最后一项")
        );
        assert!(value.len() <= 640);
    }
}
