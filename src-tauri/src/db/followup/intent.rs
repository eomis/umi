//! Deliberately small, whole-utterance grammar. No fuzzy title matches,
//! model-selected scope, substring triggers or last-message inference.

// Accept a task number at either boundary. The remaining text must be one
// complete command; a second reference, different recipient or condition fails.
fn number(text: &str) -> Option<(i64, &str)> {
    let rest = text.strip_prefix(['u', 'm'])?;
    let digits = rest.strip_prefix('-').unwrap_or(rest);
    let n = digits.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0
        || (n < 3 && !rest.starts_with('-'))
        || digits[n..].starts_with(|c: char| c.is_ascii_alphabetic())
    {
        return None;
    }
    let id = digits[..n].parse().ok()?;
    (id > 0).then_some((
        id,
        digits[n..].trim_start_matches([' ', ':', '：', ',', '，']),
    ))
}

fn scope(text: &str, linked: Option<i64>) -> Option<(i64, &str)> {
    if let Some((id, tail)) = number(text) {
        return linked.is_none_or(|other| other == id).then_some((id, tail));
    }
    if let Some(pos) = text.rfind(['u', 'm']) {
        let head = &text[..pos];
        if !head.ends_with(|c: char| c.is_ascii_alphanumeric()) {
            if let Some((id, "")) = number(&text[pos..]) {
                let head = head.trim_end();
                let action = head
                    .strip_suffix(" for")
                    .or_else(|| head.strip_suffix(" on"))
                    .unwrap_or(head);
                return linked
                    .is_none_or(|other| other == id)
                    .then_some((id, action));
            }
        }
    }
    linked.map(|id| (id, text))
}

fn directive(text: &str) -> Option<bool> {
    let text = text.trim_end_matches(['。', '！', '!', '.']).trim();
    // A question about a possible action is not authorization. A complete
    // imperative followed by a conventional courtesy tag is still a request.
    let text = text
        .strip_suffix(", please?")
        .or_else(|| {
            let (request, tag) = text.rsplit_once(['，', ','])?;
            matches!(tag.trim(), "可以吗？" | "好吗？" | "好吗?" | "可以吗?").then_some(request)
        })
        .unwrap_or(text);
    let text = ["please ", "麻烦你", "请你", "麻烦", "请"]
        .iter()
        .find_map(|p| text.strip_prefix(p))
        .unwrap_or(text)
        .trim();
    let text = text
        .strip_prefix("先")
        .or_else(|| text.strip_prefix("暂时"))
        .unwrap_or(text);
    let text = text.strip_suffix("了").unwrap_or(text);
    if let Some((negative, positive)) = text.split_once(['，', ',']) {
        // A negated pause alone is not a state transition. Require an explicit
        // continuation and reject competing directives or a different target.
        if matches!(
            negative,
            "别暂停跟进" | "不要暂停跟进" | "别停止跟进" | "不要停止跟进"
        ) {
            let next = positive.trim();
            let next = next
                .strip_prefix("明天")
                .or_else(|| next.strip_prefix("今天"))
                .unwrap_or(next);
            let next = next
                .strip_prefix("务必")
                .or_else(|| next.strip_prefix("请"))
                .unwrap_or(next);
            return matches!(next, "继续" | "继续跟进" | "恢复跟进").then_some(false);
        }
        return None;
    }
    for suffix in [
        "这件事的跟进",
        "这个事项的跟进",
        "该事项的跟进",
        "对此事项的跟进",
        "跟进这件事",
        "跟进",
    ] {
        if let Some(verb) = text.strip_suffix(suffix) {
            return match verb {
                "暂停" | "停止" | "不要" | "不用" | "别" | "无需" | "别再" | "不要再" => {
                    Some(true)
                }
                "继续" | "恢复" | "重新" | "取消暂停" | "撤销暂停" | "撤回暂停" => {
                    Some(false)
                }
                _ => None,
            };
        }
    }
    let text = text
        .strip_suffix(" for this task")
        .or_else(|| text.strip_suffix(" on this task"))
        .unwrap_or(text);
    if let Some((verb, "follow-ups" | "follow up" | "follow-up" | "followups" | "following up")) =
        text.split_once(' ')
    {
        return match verb {
            "don't" if text == "don't follow up" => Some(true),
            "pause" | "stop" => Some(true),
            "resume" | "continue" | "keep" => Some(false),
            _ => None,
        };
    }
    match text {
        "不用提醒"
        | "不用提醒我"
        | "不要提醒我"
        | "别再提醒我"
        | "不要再提醒我"
        | "stop reminding me"
        | "don't remind me"
        | "do not remind me"
        | "no more follow-ups"
        | "do not follow up"
        | "don't follow up again" => Some(true),
        "恢复提醒"
        | "继续提醒我"
        | "恢复提醒我"
        | "resume reminders"
        | "remind me again"
        | "start following up again" => Some(false),
        _ => None,
    }
}

// A quoted command is inert unless the entire message explicitly retracts it.
fn retraction(text: &str) -> Option<bool> {
    let inner = text
        .strip_prefix("上次说的")
        .or_else(|| text.strip_prefix("之前说的"))
        .and_then(|t| t.strip_suffix("作废"))
        .or_else(|| text.strip_prefix("撤回"))
        .or_else(|| text.strip_prefix("撤销"))
        .or_else(|| text.strip_prefix("i take back "))
        .or_else(|| text.strip_prefix("retract "))?;
    [
        ('‘', '’'),
        ('“', '”'),
        ('「', '」'),
        ('"', '"'),
        ('\'', '\''),
    ]
    .into_iter()
    .find_map(|(left, right)| inner.trim().strip_prefix(left)?.strip_suffix(right))
    .and_then(directive)
    .map(|paused| !paused)
}

pub(super) fn command(raw: &str, linked: Option<i64>) -> Option<(i64, bool)> {
    if raw.len() > 320 || raw.contains(['\n', '\r']) {
        return None;
    }
    let text = raw.trim().to_lowercase().replace("don’t", "don't");
    let text = text.trim_end_matches(['。', '！', '!', '.']).trim();
    let (task, request) = scope(text, linked)?;
    let paused = retraction(request).or_else(|| directive(request))?;
    Some((task, paused))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_explicit_scope_and_a_complete_directive() {
        for text in [
            "别暂停跟进",
            "不要暂停跟进",
            "不用提醒小王，提醒我就行",
            "‘不用跟进’",
            "他说暂停跟进",
            "考虑暂停跟进",
            "暂停跟进？",
            "要不要恢复跟进？",
            "如果延期就暂停跟进",
            "pause follow-ups?",
            "should we stop following up?",
            "he said stop following up",
            "don't pause follow-ups",
            "do not stop following up",
            "stop reminding Alice",
            "resume follow-ups next week",
            "U-003 暂停跟进",
            "U-001 U-003 暂停跟进",
            "暂停跟进，恢复跟进",
            "pause follow-ups for U-002",
            "暂停跟进\n仅作示例",
        ] {
            assert_eq!(command(text, Some(1)), None, "{text}");
        }
        assert_eq!(command("暂停跟进", None), None);
        assert_eq!(
            command("Don't follow up on this task.", Some(1)),
            Some((1, true))
        );
        assert_eq!(command("U-001, do not remind me", None), Some((1, true)));
        assert_eq!(command("请先暂停这个事项的跟进", Some(1)), Some((1, true)));
        assert_eq!(
            command("U-001：先不要跟进，可以吗？", None),
            Some((1, true))
        );
        assert_eq!(
            command("PLEASE pause follow-ups for M-012.", None),
            Some((12, true))
        );
        assert_eq!(command("恢复跟进 U-012", None), Some((12, false)));
        assert_eq!(command("上次说的‘不用跟进’作废", Some(1)), Some((1, false)));
        assert_eq!(
            command("I take back \"pause follow-ups\".", Some(1)),
            Some((1, false))
        );
        assert_eq!(
            command("别暂停跟进，明天务必继续", Some(1)),
            Some((1, false))
        );
    }
}
