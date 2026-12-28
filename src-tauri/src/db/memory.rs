//! Small persistent profile and query-time recall. Only the host can select memories.
mod learning;
mod patterns;
use super::*;
pub(super) use learning::{attach, Suggestion};
pub(super) use patterns::{dismiss, expire, patterns, reject_pending, Pattern};
use std::collections::BTreeSet;

// SQLite unicode61 treats unsegmented Chinese as a single word. Feed explicit
// overlapping pairs plus whole Latin words, never a raw MATCH expression.
pub(super) fn terms(s: &str) -> BTreeSet<String> {
    let mut tokens = BTreeSet::new();
    let mut previous = None;
    let mut word = String::new();
    for c in s.chars().chain([' ']) {
        if c.is_ascii_alphanumeric() {
            word.push(c.to_ascii_lowercase());
            previous = None;
            continue;
        }
        if word.len() > 1 {
            tokens.insert(std::mem::take(&mut word));
        } else {
            word.clear()
        }
        if c.is_alphanumeric() {
            if let Some(prev) = previous {
                let pair = format!("{prev}{c}");
                if !matches!(
                    pair.as_str(),
                    "我的"
                        | "帮我"
                        | "可以"
                        | "一个"
                        | "一下"
                        | "需要"
                        | "喜欢"
                        | "希望"
                        | "请你"
                        | "怎么"
                        | "什么"
                        | "这个"
                        | "那个"
                ) {
                    tokens.insert(pair);
                }
            }
            previous = Some(c);
        } else {
            previous = None;
        }
    }
    tokens
}

pub(super) fn index(db: &Connection, id: i64, body: &str, usage: &str) -> Result<()> {
    write_terms(db, id, terms(body), usage)
}
fn write_terms(db: &Connection, id: i64, tokens: BTreeSet<String>, usage: &str) -> Result<()> {
    db.execute("DELETE FROM memory_terms WHERE rowid=?", [id])?;
    if usage == "relevant" {
        let words = tokens.into_iter().collect::<Vec<_>>().join(" ");
        db.execute(
            "INSERT INTO memory_terms(rowid,terms) VALUES (?,?)",
            params![id, words],
        )?;
    }
    Ok(())
}
pub(super) fn migrate(db: &Connection) -> Result<()> {
    db.execute_batch(include_str!("../../migrations/004.sql"))?;
    let mut rows = db.prepare("SELECT id,body FROM memories")?;
    for row in rows.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (id, body) = row?;
        index(db, id, &body, "relevant")?;
    }
    Ok(())
}
pub(super) fn edit(
    tx: &Connection,
    id: Option<i64>,
    body: &str,
    usage: Option<String>,
    category: Option<String>,
) -> Result<i64> {
    let body = validate(body, 1000)?;
    let category = match (category, id) {
        (Some(value), _) => value,
        (None, Some(id)) => {
            tx.query_row("SELECT category FROM memories WHERE id=?", [id], |r| {
                r.get(0)
            })?
        }
        _ => "user".into(),
    };
    if !matches!(category.as_str(), "user" | "memory") {
        return Err(Error::Invalid);
    }
    let usage = match (usage, id) {
        (Some(value), _) => value,
        (None, Some(id)) => {
            tx.query_row("SELECT usage FROM memories WHERE id=?", [id], |r| r.get(0))?
        }
        _ => "relevant".into(),
    };
    if !matches!(usage.as_str(), "always" | "relevant" | "paused") {
        return Err(Error::Invalid);
    }
    if usage == "always"
        && tx.query_row(
            "SELECT count(*)>=3 FROM memories WHERE usage='always' AND id IS NOT ?",
            [id],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Err(Error::ProfileLimit);
    }
    let mut others = tx.prepare("SELECT body FROM memories WHERE id IS NOT ?")?;
    for existing in others.query_map([id], |row| row.get::<_, String>(0))? {
        if patterns::signature(&existing?) == patterns::signature(body) {
            return Err(Error::MemoryDuplicate);
        }
    }
    patterns::clear_match(tx, body)?;
    let key = if let Some(id) = id {
        changed(tx.execute(
            "UPDATE memories SET
             evidence=CASE WHEN body=?1 AND category=?4 THEN evidence ELSE '[]' END,
             message=CASE WHEN body=?1 AND category=?4 THEN message ELSE NULL END,
             body=?1,usage=?2,category=?4 WHERE id=?3",
            params![body, usage, id, category],
        )?)?;
        id
    } else {
        tx.execute(
            "INSERT INTO memories(body,usage,category) VALUES(?,?,?)",
            params![body, usage, category],
        )?;
        tx.last_insert_rowid()
    };
    patterns::refresh(tx, key, body, &usage)?;
    Ok(key)
}
pub(super) fn recall<'a>(
    db: &Connection,
    w: &'a Workspace,
    text: &str,
    scope: Option<i64>,
) -> Result<Vec<&'a Memory>> {
    let mut profile = w
        .memories
        .iter()
        .filter(|m| m.usage == "always")
        .collect::<Vec<_>>();
    let mut keywords = terms(&text.chars().take(800).collect::<String>());
    if let Some(task) = w.tasks.iter().find(|t| Some(t.id) == scope) {
        keywords.extend(terms(&task.title))
    }
    // Short references often carry little lexical evidence on their own.
    if scope.is_none() && crate::context::continuation(text) {
        let mut turns = w.messages.iter().rev().skip(1).take(8);
        if let Some(m) = turns.find(|m| {
            m.role == "user"
                && m.task.is_none()
                && !m.undone
                && !w.retired.contains(&m.id)
                && !crate::context::continuation(&crate::context::instruction(&m.body))
        }) {
            keywords.extend(terms(
                &crate::context::instruction(&m.body)
                    .chars()
                    .take(180)
                    .collect::<String>(),
            ));
        }
    }
    let list = scope.is_none()
        && [
            "我的习惯",
            "我的偏好",
            "你记得我",
            "你记住了",
            "我的记忆",
            "协作约定",
            "工作方式",
        ]
        .iter()
        .any(|p| text.contains(p));
    let category = if text.contains("协作约定") || text.contains("工作方式") {
        Some("memory")
    } else if text.contains("我的偏好") || text.contains("我的习惯") {
        Some("user")
    } else {
        None
    };
    let ids = if list {
        w.memories
            .iter()
            .filter(|m| m.usage == "relevant" && category.is_none_or(|c| c == m.category))
            .take(5)
            .map(|m| m.id)
            .collect()
    } else if !keywords.is_empty() {
        let query = keywords
            .into_iter()
            .take(72)
            .map(|t| format!("\"{t}\""))
            .collect::<Vec<_>>()
            .join(" OR ");
        let mut stmt=db.prepare("SELECT rowid FROM memory_terms WHERE memory_terms MATCH ? ORDER BY rank,rowid DESC LIMIT 5")?;
        let rows = stmt.query_map([query], |r| r.get::<_, i64>(0))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    } else {
        vec![]
    };
    let mut remaining = 1500;
    for id in ids {
        if let Some(m) = w
            .memories
            .iter()
            .find(|m| m.id == id && m.usage == "relevant")
        {
            let n = m.body.chars().count();
            if n <= remaining {
                profile.push(m);
                remaining -= n;
            }
        }
    }
    // Manual and always-on entries win over automatic evidence. Keep the
    // original relevance order within each class.
    profile.sort_by_key(|m| (m.usage != "always", m.message.is_some()));
    let mut selected: Vec<&Memory> = vec![];
    for item in profile {
        if !selected
            .iter()
            .any(|m| patterns::conflicts(&m.body, &item.body))
        {
            selected.push(item);
        }
    }
    Ok(selected)
}

#[cfg(test)]
mod tests;
