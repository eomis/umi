//! Only local, committed user turns count. Pending patterns are never sent to a provider.
use super::*;

#[derive(Debug, Serialize)]
pub(crate) struct Pattern {
    id: i64,
    body: String,
    category: String,
    pub(super) evidence: Vec<i64>,
}

pub(in crate::db) fn patterns(db: &Connection) -> Result<Vec<Pattern>> {
    let mut q = db.prepare(
        "SELECT min(message), min(body), category, json_group_array(message ORDER BY message)
         FROM observations WHERE day>=date('now','localtime','-89 days')
         GROUP BY category,signature ORDER BY max(message) DESC",
    )?;
    let rows = q.query_map([], |r| {
        Ok(Pattern {
            id: r.get(0)?,
            body: r.get(1)?,
            category: r.get(2)?,
            evidence: decode(r, 3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(in crate::db) fn expire(db: &Connection) -> Result<()> {
    db.execute(
        "INSERT OR IGNORE INTO retired_sources SELECT message FROM observations
        WHERE day<date('now','localtime','-89 days')",
        [],
    )?;
    if db.execute(
        "DELETE FROM observations WHERE day<date('now','localtime','-89 days')",
        [],
    )? > 0
    {
        db.execute("UPDATE memory_clock SET version=version+1 WHERE id=1", [])?;
    }
    Ok(())
}

pub(in crate::db) fn dismiss(db: &Connection, id: i64) -> Result<()> {
    let filter =
        "(category,signature)=(SELECT category,signature FROM observations WHERE message=?1)";
    db.execute(
        &format!(
            "INSERT OR IGNORE INTO retired_sources SELECT message FROM observations WHERE {filter}"
        ),
        [id],
    )?;
    if db.execute(&format!("DELETE FROM observations WHERE {filter}"), [id])? == 0 {
        return Err(Error::Conflict);
    }
    db.execute("UPDATE memory_clock SET version=version+1 WHERE id=1", [])?;
    Ok(())
}

pub(super) fn signature(body: &str) -> String {
    // Preserve negation, digits and operators. Do not merge by fuzzy similarity.
    body.trim_end_matches(['。', '！', '!', '.'])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

// Only treat explicit opposites with the same surrounding words as a
// conflict. A shared topic alone ("Wednesday") is not a conflict.
pub(super) fn conflicts(a: &str, b: &str) -> bool {
    let a = signature(a);
    let b = signature(b);
    if a == b {
        return true;
    }
    [
        ("不再", ""),
        ("不要", ""),
        ("不用", ""),
        ("不", ""),
        ("禁止", "允许"),
        ("开启", "关闭"),
        ("始终", "从不"),
        ("中文", "英文"),
        ("简体", "繁体"),
        ("先给", "最后给"),
        ("do not ", ""),
        ("don't ", ""),
        ("not ", ""),
        ("never ", "always "),
        ("english", "chinese"),
        ("enable ", "disable "),
    ]
    .iter()
    .any(|(left, right)| {
        (a.contains(left) && a.replacen(left, right, 1) == b)
            || (b.contains(left) && b.replacen(left, right, 1) == a)
    })
}

pub(super) fn blocked(db: &Connection, body: &str, except: i64) -> Result<bool> {
    let mut stmt = db.prepare("SELECT body FROM memories WHERE id!=?")?;
    for saved in stmt.query_map([except], |r| r.get::<_, String>(0))? {
        if conflicts(&saved?, body) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn clear_match(db: &Connection, body: &str) -> Result<()> {
    for row in patterns(db)? {
        if conflicts(&row.body, body) {
            dismiss(db, row.id)?;
        }
    }
    Ok(())
}

pub(super) fn observe(
    db: &Connection,
    message: i64,
    input: &str,
    body: &str,
    category: &str,
) -> Result<Option<String>> {
    let key = signature(body);
    if key.chars().count() < 4
        || input.contains("不必")
        || input.contains("别再")
        || input.contains("不再")
        || body.chars().count() > 120
        || terms(input).is_disjoint(&terms(body))
    {
        return Ok(None);
    }
    expire(db)?;
    // Opposite observations are not votes for two competing defaults.
    // A fresh day starts new evidence for the changed practice.
    for row in patterns(db)? {
        if row.category == category && signature(&row.body) != key && conflicts(&row.body, body) {
            dismiss(db, row.id)?;
        }
    }
    let inserted = db.execute(
        "INSERT OR IGNORE INTO observations(message,signature,body,category,day)
         SELECT id,?1,?2,?3,date(created,'unixepoch','localtime')
         FROM messages WHERE id=?4 AND role='user' AND date(created,'unixepoch','localtime')>=date('now','localtime','-89 days')
         AND NOT EXISTS(SELECT 1 FROM retired_sources WHERE message=?4)",
        params![key, body, category, message],
    )?;
    if inserted == 0 {
        // A second copy on the same day must not reappear after dismissal.
        db.execute(
            "INSERT OR IGNORE INTO retired_sources SELECT ?1
            WHERE NOT EXISTS(SELECT 1 FROM observations WHERE message=?1)",
            [message],
        )?;
        return Ok(None);
    }
    let added = db.execute(
        "INSERT INTO memories(body,message,category,evidence)
         SELECT ?1,?2,?3,json_group_array(message ORDER BY message)
         FROM observations WHERE signature=?4 AND category=?3
         AND day>=date('now','localtime','-89 days') HAVING count(*)>=3",
        params![body, message, category, key],
    )?;
    if added == 0 {
        return Ok(None);
    }
    let id = db.last_insert_rowid();
    refresh(db, id, body, "relevant")?;
    db.execute("DELETE FROM observations WHERE signature=?", [key])?;
    Ok(Some(format!(
        "\n根据三天的对话，已记住「{body}」。可在设置中查看依据或修改。"
    )))
}

// Rebuild from the active evidence only. Raw quotes and even the extra terms
// stay on-device. The provider receives only the selected memory body.
pub(super) fn refresh(db: &Connection, id: i64, body: &str, usage: &str) -> Result<()> {
    let mut tokens = terms(body);
    if usage == "relevant" {
        let mut stmt = db.prepare(
            "SELECT m.body FROM memories p JOIN json_each(p.evidence) e
             JOIN messages m ON m.id=e.value WHERE p.id=? AND m.role='user'",
        )?;
        let mut counts = std::collections::BTreeMap::new();
        for input in stmt.query_map([id], |r| r.get::<_, String>(0))? {
            let short = crate::context::instruction(&input?)
                .chars()
                .take(300)
                .collect::<String>();
            for term in terms(&short) {
                if term.chars().count() <= 12 && !term.chars().any(|c| c.is_ascii_digit()) {
                    *counts.entry(term).or_insert(0) += 1;
                }
            }
        }
        let mut recurring = counts
            .into_iter()
            .filter(|(_, n)| *n >= 2)
            .collect::<Vec<_>>();
        recurring.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        tokens.extend(recurring.into_iter().take(12).map(|(term, _)| term));
    }
    write_terms(db, id, tokens, usage)
}

// An explicit rejection resets an unconfirmed pattern. Do not let a one-off
// exception (or an ambiguous paraphrase) erase earlier evidence.
pub(in crate::db) fn reject_pending(db: &Connection, input: &str) -> Result<()> {
    if !["以后", "今后", "从现在起", "from now on", "going forward"]
        .iter()
        .any(|v| input.contains(v))
        || ["这次", "临时", "？", "?", "比如", "假设", "也许", "可能"]
            .iter()
            .any(|v| input.contains(v))
    {
        return Ok(());
    }
    for row in patterns(db)? {
        if [
            "不用", "不要", "不必", "不再", "别再", "stop ", "do not ", "don't ",
        ]
        .iter()
        .any(|v| input.contains(&format!("{v}{}", signature(&row.body))))
        {
            dismiss(db, row.id)?;
        }
    }
    Ok(())
}
