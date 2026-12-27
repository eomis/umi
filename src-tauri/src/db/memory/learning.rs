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
// the unique best lexical match among the visible rows of this category.
fn unique_match(input: &str, old: &Memory, rows: &[&Memory]) -> bool {
    let query = terms(input);
    let score = |row: &Memory| terms(&row.body).intersection(&query).count();
    let best = score(old);
    best > 0
        && rows
            .iter()
            .filter(|row| row.category == old.category && row.id != old.id)
            .all(|row| score(row) < best)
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
        if excluded(input) || excluded(&body.to_lowercase()) {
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
            if !correction || !unique_match(input, old, rows) {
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
