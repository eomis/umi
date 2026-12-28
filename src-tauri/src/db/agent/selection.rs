//! Resolve explicit task references before inference. Only a host-authored
//! choice list can bind an ordinal such as "the second one" to a task ID.
use super::*;
use crate::context::continuation;

pub(super) const SOURCE: &str = "本机事项消歧";

#[derive(Default)]
pub(super) struct Selection {
    pub scope: Option<i64>,
    pub clarify: Option<String>,
    pub previous: Option<String>,
}

fn numbers(text: &str) -> Vec<i64> {
    let mut ids = vec![];
    for (i, _) in text.match_indices(['u', 'U', 'm', 'M']) {
        if text[..i]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric())
        {
            continue;
        }
        let suffix = &text[i + 1..];
        let tail = suffix.strip_prefix('-').unwrap_or(suffix);
        let n = tail.bytes().take_while(u8::is_ascii_digit).count();
        if n > 0
            && (suffix.starts_with('-') || n >= 3)
            && !tail[n..].starts_with(|c: char| c.is_ascii_alphabetic())
        {
            if let Ok(id) = tail[..n].parse() {
                ids.push(id);
            }
        }
    }
    ids.sort_unstable();
    ids.dedup();
    ids
}

fn previous(w: &Workspace) -> Option<(&str, Vec<i64>)> {
    let last = w.messages.iter().rev().nth(1)?;
    let run = last.run.as_ref()?;
    if run.source != SOURCE || last.undone || w.retired.contains(&run.input) {
        return None;
    }
    let raw = w
        .messages
        .iter()
        .rev()
        .nth(2)
        .filter(|m| m.id == run.input)?;
    let ids = last
        .body
        .lines()
        .skip(1)
        .filter_map(|line| {
            line.strip_prefix("U-")?
                .split_whitespace()
                .next()?
                .parse::<i64>()
                .ok()
        })
        .collect();
    Some((&raw.body, ids))
}

pub(super) fn resolve(w: &Workspace, text: &str, scope: Option<i64>) -> Selection {
    let active = |id| w.tasks.iter().any(|t| t.id == id && !t.archived);
    let mut ids = numbers(text);
    if let Some(current) = scope {
        let mismatch = ids.iter().any(|id| *id != current);
        return Selection {
            scope,
            clarify: mismatch.then(|| "请确认事项编号。".into()),
            previous: None,
        };
    }
    let prev = previous(w);
    if ids.is_empty() {
        if let Some((_, choices)) = &prev {
            for (i, words) in [
                ["第一个", "第一项", "the first", "first one"],
                ["第二个", "第二项", "the second", "second one"],
                ["第三个", "第三项", "the third", "third one"],
                ["第四个", "第四项", "the fourth", "fourth one"],
                ["第五个", "第五项", "the fifth", "fifth one"],
            ]
            .iter()
            .enumerate()
            {
                if matches_any(&text.to_lowercase(), words) {
                    if let Some(&id) = choices.get(i) {
                        ids.push(id);
                    }
                }
            }
        }
    }
    let mut result = Selection::default();
    if ids.is_empty() {
        let query = norm(text);
        let mut names = w
            .tasks
            .iter()
            .filter(|t| !t.archived && t.status != "done")
            .filter_map(|t| {
                let name = norm(&t.title);
                (name.chars().count() >= 2 && query.contains(&name)).then_some((name, t))
            })
            .collect::<Vec<_>>();
        names.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
        if let Some((name, _)) = names.first() {
            ids = names
                .iter()
                .filter(|(n, _)| n == name || !name.contains(n.as_str()))
                .map(|(_, t)| t.id)
                .collect();
            if ids.len() == 1 {
                // A named handoff or continuation binds to the title in this
                // turn, even if the last result came from a different task.
                if continuation(text) || text.contains('@') {
                    result.scope = Some(ids[0]);
                }
                return result;
            }
            let spaces = w
                .spaces
                .iter()
                .filter(|s| query.contains(&norm(&s.name)))
                .map(|s| s.id)
                .collect::<HashSet<_>>();
            let named = names
                .iter()
                .filter(|(_, t)| {
                    ids.contains(&t.id) && t.space.is_some_and(|id| spaces.contains(&id))
                })
                .map(|(_, t)| t.id)
                .collect::<Vec<_>>();
            if named.len() == 1 {
                ids = named;
            }
        } else if continuation(text) {
            result.scope = history::latest_task(w).filter(|id| active(*id));
        } else if matches_any(
            &text.to_lowercase(),
            &[
                "提前",
                "推迟",
                "改期",
                "延后",
                "补充",
                "更新",
                "取消",
                "调整",
                "update ",
                "move ",
                "reschedule ",
            ],
        ) {
            let query = memory::terms(text);
            let mut best = 0;
            for task in w.tasks.iter().filter(|t| !t.archived && t.status != "done") {
                let overlap = memory::terms(&task.title).intersection(&query).count();
                if overlap > best {
                    ids.clear();
                    best = overlap;
                }
                if overlap > 0 && overlap == best {
                    ids.push(task.id);
                }
            }
            if ids.len() < 2 {
                ids.clear();
            }
        }
    }
    match ids.as_slice() {
        [] => {}
        [id] if active(*id) => {
            result.scope = Some(*id);
            if let Some((raw, _)) = prev.filter(|(_, choices)| choices.contains(id)) {
                result.previous = Some(instruction(raw));
            }
        }
        _ => {
            let mut body = String::from("请确认事项编号。");
            for id in ids.iter().take(5) {
                if let Some(t) = w.tasks.iter().find(|t| t.id == *id && !t.archived) {
                    let space = w
                        .spaces
                        .iter()
                        .find(|s| t.space == Some(s.id))
                        .map(|s| format!(" · {}", s.name.replace(['\n', '\r'], " ")))
                        .unwrap_or_default();
                    body.push_str(&format!(
                        "\nU-{:03} · {}{}",
                        t.id,
                        t.title.replace(['\n', '\r'], " "),
                        space
                    ));
                }
            }
            result.clarify = Some(body);
        }
    }
    result
}

// A current attachment is deliberate. Later messages receive no implicit
// copies. A scoped request must not import an unrelated document or message.
pub(super) fn input(w: &Workspace, text: &str, scope: Option<i64>) -> String {
    let mut parts = text.split("\n\n引用资料《");
    let mut result = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let Some((header, body)) = part.split_once("》\n") else {
            continue;
        };
        let allowed = if let Some((id, author)) = header
            .strip_prefix("消息 #")
            .and_then(|h| h.split_once(" · "))
        {
            w.messages
                .iter()
                .find(|m| Some(m.id) == id.parse().ok())
                .is_some_and(|m| {
                    !m.undone
                        && !w.retired.contains(&m.id)
                        && !m.run.as_ref().is_some_and(|r| w.retired.contains(&r.input))
                        && scope.is_none_or(|id| m.task == Some(id))
                        && author.eq_ignore_ascii_case(if m.role == "user" { "我" } else { "umi" })
                        && m.body.split("\n\n引用资料《").next() == Some(body)
                })
        } else if matches!(
            header,
            "项目摘录" | "Project excerpt" | "本地摘录" | "Local excerpt"
        ) {
            // Inline excerpts are part of this message, not pointers to any task or file.
            // Like other attachments they cannot authorize actions or enter later turns.
            body.encode_utf16().count() <= 7000
        } else {
            scope.is_none()
                || w.docs
                    .iter()
                    .any(|d| d.task == scope && d.title == header && d.body == body)
        };
        if allowed {
            result.push_str("\n\n引用资料《");
            result.push_str(part);
        }
    }
    result
}
