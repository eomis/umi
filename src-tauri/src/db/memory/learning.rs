//! The model may propose a change. The host owns the snapshot and the transaction.
use super::*;
use serde_json::{json, Value};

fn editable(row: &Memory) -> bool {
    row.message.is_some() && row.usage == "relevant"
}
pub(in crate::db) fn attach(context: &mut Value, rows: &[&Memory], can_learn: bool) {
    let (mut preferences, mut conventions, mut targets) = (vec![], vec![], vec![]);
    for row in rows {
        let (list, key) = if row.category == "user" {
            (&mut preferences, "preferences")
        } else {
            (&mut conventions, "conventions")
        };
        if can_learn && editable(row) {
            targets.push(json!({"id":row.id,"list":key,"index":list.len()}));
        }
        list.push(&row.body);
    }
    context["preferences"] = json!(preferences);
    context["conventions"] = json!(conventions);
    if can_learn {
        context["editableMemory"] = json!(targets);
    }
}

// A model-selected id alone is insufficient. Require the selected row to be
// the unique best lexical match in the entire category, even outside the recall window.
fn unique_match(db: &Connection, input: &str, old: &Memory) -> Result<bool> {
    let query = terms(input);
    let score = |body: &str| terms(body).intersection(&query).count();
    let best = score(&old.body);
    if best == 0 {
        return Ok(false);
    }
    let mut stmt = db.prepare("SELECT body FROM memories WHERE category=? AND id!=?")?;
    for row in stmt.query_map(params![old.category, old.id], |r| r.get::<_, String>(0))? {
        if score(&row?) >= best {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(in crate::db) struct Suggestion<'a> {
    pub body: &'a str,
    pub basis: &'a str,
    pub category: &'a str,
    pub target: i64,
}
fn contains(text: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| text.contains(p))
}
fn excluded(s: &str) -> bool {
    contains(
        s,
        &[
            "今天",
            "今晚",
            "这次",
            "这回",
            "临时",
            "这周",
            "本月",
            "本次",
            "仅限",
            "截至",
            "截止到",
            "有效期",
            "暂时",
            "for now",
            "this week",
            "until ",
            "temporary",
            "just this",
            "for today",
            "once only",
            "本周",
            "明天",
            "下周",
            "密码",
            "口令",
            "密钥",
            "验证码",
            "token",
            "secret",
            "api key",
            "api_key",
            "sk-",
            "不要记",
            "别记",
            "不用记",
            "忘掉",
            "忘记",
            "删除记忆",
            "清除记忆",
            "不要保存",
            "do not remember",
            "don't remember",
            "today",
            "tomorrow",
            "this time",
            "password",
            "forget ",
        ],
    )
}
impl Suggestion<'_> {
    // Invalid suggestions must not discard a legitimate task update or create a
    // second record when the proposed correction cannot be applied.
    pub(in crate::db) fn apply(
        &self,
        tx: &rusqlite::Transaction<'_>,
        message: i64,
        input: &str,
        rows: &[&Memory],
    ) -> Result<Option<String>> {
        let Ok(body) = validate(self.body, 500) else {
            return Ok(None);
        };
        let category = match self.category {
            "" if self.target == 0 => "user", // pre-v5 responses
            "user" | "memory" => self.category,
            _ => return Ok(None),
        };
        if excluded(input) || excluded(&body.to_lowercase()) || input.is_empty() {
            return Ok(None);
        }
        // No replay from old history after deletion. Legacy decisions may
        // omit the basis field, but they still need evidence after retirement.
        let grounded = !terms(input).is_disjoint(&terms(body));
        let needs_evidence = !self.basis.is_empty()
            || tx.query_row("SELECT EXISTS(SELECT 1 FROM retired_sources)", [], |row| {
                row.get::<_, bool>(0)
            })?;
        if needs_evidence && !grounded {
            return Ok(None);
        }
        // Discussing the topic again ("Wednesday") is insufficient evidence
        // for restoring an old rule ("no meetings on Wednesday").
        if needs_evidence
            && self.target == 0
            && self.basis != "observed"
            && !patterns::signature(input).contains(&patterns::signature(body))
            && !contains(
                input,
                &[
                    "记住",
                    "习惯",
                    "喜欢",
                    "偏好",
                    "总是",
                    "一般",
                    "通常",
                    "以后",
                    "今后",
                    "每次",
                    "默认",
                    "一直",
                    "remember",
                    "prefer",
                    "always",
                    "usually",
                    "by default",
                    "from now on",
                ],
            )
        {
            return Ok(None);
        }
        if patterns::blocked(tx, body, self.target)? {
            if self.target == 0 && grounded {
                tx.execute("INSERT OR IGNORE INTO retired_sources VALUES(?)", [message])?;
            }
            return Ok(None);
        }
        let correction = contains(
            input,
            &[
                "改成",
                "改为",
                "换成",
                "改到",
                "改回",
                "调整为",
                "不再",
                "更正",
                "纠正",
                "instead of",
                "change my",
                "switch from",
                "correction",
                "replace my",
                "no longer",
            ],
        );
        match self.basis {
            "observed" if self.target == 0 && !correction => {
                return patterns::observe(tx, message, input, body, category)
            }
            "" | "explicit" => {}
            _ => return Ok(None),
        }
        let (id, verb) = if self.target == 0 {
            if correction {
                return Ok(None);
            }
            let inserted = tx.execute(
                "INSERT INTO memories(body,message,category) VALUES(?,?,?)
                 ON CONFLICT(body) DO NOTHING",
                params![body, message, category],
            )?;
            if inserted == 0 {
                return Ok(None);
            }
            (tx.last_insert_rowid(), "已记住")
        } else {
            let Some(old) = rows
                .iter()
                .find(|m| m.id == self.target && m.category == category && editable(m))
            else {
                return Ok(None);
            };
            if !correction || !unique_match(tx, input, old)? {
                return Ok(None);
            }
            let updated = tx.execute(
                "UPDATE memories SET body=?1,message=?2,evidence='[]'
                 WHERE id=?3 AND message=?4 AND usage='relevant'
                 AND NOT EXISTS(SELECT 1 FROM memories WHERE body=?1)",
                params![body, message, old.id, old.message],
            )?;
            if updated == 0 {
                return Ok(None);
            }
            (old.id, "已更新记忆为")
        };
        patterns::clear_match(tx, body)?;
        index(tx, id, body, "relevant")?;
        Ok(Some(format!("\n{verb}「{body}」，可在设置中修改或删除。")))
    }
}
