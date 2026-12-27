//! Pack whole exchanges from newest to oldest. Older material is retrieved
//! from local originals, never from a second model or a permanent AI summary.
use super::*;
use crate::context::Budget;

fn message(m: &Message) -> Value {
    json!({"role":m.role,"body":m.body,"task":m.task,"time":m.created})
}
fn visible(m: &Message, retired: &HashSet<i64>, scope: Option<i64>) -> bool {
    !m.undone
        && !retired.contains(&m.id)
        && !m.run.as_ref().is_some_and(|r| retired.contains(&r.input))
        && scope.is_none_or(|id| m.task == Some(id))
}
pub(super) fn latest_task(w: &Workspace) -> Option<i64> {
    w.messages
        .iter()
        .rev()
        .skip(1)
        .find(|m| {
            !m.undone
                && !w.retired.contains(&m.id)
                && !m.run.as_ref().is_some_and(|r| w.retired.contains(&r.input))
        })
        .and_then(|m| m.task)
}

// A single large exchange can exceed even the entire history allowance.
// Preserve both ends, especially late choices and corrections. Mark any gap.
fn abridge(text: &str, room: Budget) -> String {
    if room.fits(text) {
        return text.to_owned();
    }
    let chars = text.chars().collect::<Vec<_>>();
    let (mut lo, mut hi) = (0, chars.len() / 2);
    let part = |n: usize| {
        format!(
            "{}\n[…中间已省略…]\n{}",
            chars[..n].iter().collect::<String>(),
            chars[chars.len() - n..].iter().collect::<String>()
        )
    };
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if room.fits(&part(mid)) {
            lo = mid
        } else {
            hi = mid - 1
        }
    }
    part(lo)
}

pub(super) fn attach(ctx: &mut Value, w: &Workspace, room: Budget) {
    let retired = w.retired.iter().copied().collect::<HashSet<_>>();
    let scope = ctx["scope"].as_i64();
    let messages = &w.messages[..w.messages.len() - 1];
    let mut chat = Vec::new();
    let mut end = messages.len();
    let mut remaining = room;
    while end > 0 {
        let tail = &messages[end - 1];
        let start = if tail.role == "assistant" {
            // Never pass a reply by itself when its source has been retired.
            if end < 2
                || tail
                    .run
                    .as_ref()
                    .is_none_or(|r| r.input != messages[end - 2].id)
                || messages[end - 2].role != "user"
            {
                end -= 1;
                continue;
            }
            end - 2
        } else {
            end - 1
        };
        let turn = &messages[start..end];
        if !turn.iter().all(|m| visible(m, &retired, scope)) {
            end = start;
            continue;
        }
        let mut group = turn.iter().map(message).collect::<Vec<_>>();
        let mut encoded = json!(group).to_string();
        if !remaining.fits(&encoded) {
            ctx["contextTrimmed"] = json!(true);
            if !chat.is_empty() {
                break;
            }
            for item in &mut group {
                let body = item["body"].as_str().unwrap_or_default();
                item["body"] = json!(abridge(body, room.portion(3, 4 * turn.len())));
            }
            encoded = json!(group).to_string();
            if !remaining.fits(&encoded) {
                break;
            }
        }
        remaining = remaining.minus(&encoded);
        chat.extend(group.into_iter().rev());
        end = start;
    }
    chat.reverse();
    ctx["chat"] = Value::Array(chat);
    if end == 0 || scope.is_some() {
        return;
    }
    let query = norm(ctx["input"].as_str().unwrap_or_default());
    let keys = trigrams(&query).collect::<HashSet<_>>();
    if keys.is_empty() {
        return;
    }
    // Choose the highest-scoring source passages across the
    // entire eligible archive. Score distinct terms, not repeated words.
    let mut hits = std::collections::BinaryHeap::new();
    let reserve = room.portion(1, 4);
    for (index, m) in messages[..end].iter().enumerate() {
        if m.role != "user" || m.task.is_some() || !visible(m, &retired, None) {
            continue;
        }
        let normalized = norm(&m.body);
        let mut matches = HashSet::new();
        let mut anchor = 0;
        for (offset, gram) in trigrams(&normalized).enumerate() {
            if keys.contains(&gram) && matches.insert(gram) {
                anchor = offset
            }
        }
        if matches.len() < keys.len().min(2) || matches.len() * 4 < keys.len().min(24) {
            continue;
        }
        hits.push((matches.len(), index, anchor));
    }
    let mut left = reserve;
    let mut earlier = Vec::new();
    while let Some((_, i, offset)) = hits.pop() {
        let m = &messages[i];
        let anchor = m
            .body
            .chars()
            .enumerate()
            .filter(|(_, c)| c.is_alphanumeric())
            .nth(offset)
            .map_or(0, |(i, _)| i);
        let from = anchor.saturating_sub(100);
        let quote = m.body.chars().skip(from).take(320).collect::<String>();
        let item = json!({"id":m.id,"time":m.created,"excerpt":quote,"partial":from>0||m.body.chars().count()>320});
        let encoded = item.to_string();
        if !left.fits(&encoded) {
            break;
        }
        left = left.minus(&encoded);
        earlier.push(item)
    }
    if !earlier.is_empty() {
        ctx["earlier"] = Value::Array(earlier)
    }
}
fn trigrams(s: &str) -> impl Iterator<Item = (char, char, char)> + '_ {
    s.chars()
        .zip(s.chars().skip(1))
        .zip(s.chars().skip(2))
        .map(|((a, b), c)| (a, b, c))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn oversized_exchange_preserves_boundaries() {
        let value = abridge(
            &format!("起点{}最后一项", "参考".repeat(4000)),
            Budget {
                bytes: 640,
                tokens: 260,
            },
        );
        assert!(
            value.starts_with("起点")
                && value.contains("中间已省略")
                && value.ends_with("最后一项")
        );
        assert!(value.len() <= 640);
    }
}
