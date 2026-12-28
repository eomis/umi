// Local check-ins consume explicit appointments. Never call a provider,
// schedule a new appointment or advance a task on the user's behalf.
use super::*;
use crate::context::instruction;
use rusqlite::OptionalExtension;

fn line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

mod intent;

// Apply only direct user input, in the transaction that saves it. Scheduled
// job instructions, model replies and inferred chat context are not commands.
pub(super) fn record(tx: &Connection, body: &str, scope: Option<i64>, comment: bool) -> Result<()> {
    let Some((task, paused)) = intent::command(&instruction(body), scope) else {
        return Ok(());
    };
    if comment {
        // The enclosing comment action already checked and bumped the revision.
        tx.execute(
            "UPDATE tasks SET followup_paused=? WHERE id=? AND archived=0",
            params![paused, task],
        )?;
    } else if tx.execute(
        "UPDATE tasks SET followup_paused=?1,revision=revision+1,updated=unixepoch()
         WHERE id=?2 AND archived=0 AND followup_paused<>?1",
        params![paused, task],
    )? == 1
    {
        history(tx, task)?;
    }
    Ok(())
}

// v9 evaluated the latest linked user text at delivery time. Recover explicit
// commands once, ignoring replies, withdrawn sources and scheduled job text.
// Never reopen dates already acknowledged by a previous version.
pub(super) fn migrate_v9(tx: &Connection) -> Result<()> {
    let mut q = tx.prepare(
        "SELECT task, body, receipt_task FROM (
           SELECT task,body,created,id,NULL AS receipt_task FROM comments c WHERE role='user'
             AND NOT EXISTS(SELECT 1 FROM jobs j WHERE j.input=c.id)
           UNION ALL SELECT m.task,m.body,m.created,m.id,r.task FROM messages m
             LEFT JOIN receipts r ON r.message=m.id
             WHERE m.role='user' AND coalesce(r.undone,0)=0
             AND (m.task IS NOT NULL OR r.task IS NOT NULL)
             AND NOT EXISTS(SELECT 1 FROM retired_sources s WHERE s.message=m.id)
         ) ORDER BY created,id",
    )?;
    let mut rows = q.query([])?;
    let mut states = std::collections::HashMap::new();
    while let Some(row) = rows.next()? {
        if let Some((id, paused)) =
            intent::command(&instruction(&row.get::<_, String>(1)?), row.get(0)?)
        {
            // Never use a model-selected receipt as the sole scope, or
            // replay a numbered command against a conflicting receipt.
            if row.get::<_, Option<i64>>(2)?.is_none_or(|task| task == id) {
                states.insert(id, paused);
            }
        }
    }
    for (id, paused) in states {
        if paused {
            tx.execute("UPDATE tasks SET followup_paused=1 WHERE id=?", [id])?;
        }
    }
    Ok(())
}

impl Store {
    pub fn review_due(&self) -> Result<usize> {
        let mut db = self.lock()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let cutoff: String = tx.query_row(
            "SELECT strftime('%Y-%m-%d %H:%M','now','localtime')",
            [],
            |r| r.get(0),
        )?;
        let due = {
            // Limit tasks, not appointments. A large backlog for one task
            // must not turn into one notification per scheduler tick.
            let mut stmt = tx.prepare(
                "SELECT t.id,t.status,t.properties,t.checklist,json_group_array(d.title ORDER BY d.day,d.time,d.id)
                 FROM dates d JOIN tasks t ON t.id=d.task
                 WHERE d.kind='跟进' AND d.acknowledged=0 AND t.archived=0 AND t.status!='done' AND t.followup_paused=0
                   AND d.day||' '||d.time<=?
                   AND NOT EXISTS (SELECT 1 FROM runs r WHERE (r.lane=t.id OR r.lane=0) AND
                    (r.state IN ('queued','running') OR (r.lane=t.id AND r.state IN ('failed','interrupted'))))
                   AND NOT EXISTS (SELECT 1 FROM jobs j WHERE j.task=t.id AND
                    (j.state IN ('running','prepared','failed','paused','interrupted')
                    OR (j.state='queued' AND j.due<=unixepoch())))
                 GROUP BY t.id ORDER BY min(d.day||d.time),t.id LIMIT 32")?;
            let rows = stmt.query_map([&cutoff], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    decode::<Properties>(r, 2)?,
                    decode::<Vec<Check>>(r, 3)?,
                    decode::<Vec<String>>(r, 4)?,
                ))
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        for (task, status, props, steps, titles) in &due {
            // The same IMMEDIATE transaction selects active tasks and publishes.
            // A failed write leaves the dates available to retry.
            tx.execute(
                "UPDATE dates SET acknowledged=1 WHERE task=? AND acknowledged=0 AND kind='跟进'
                 AND day||' '||time<=?",
                params![task, cutoff],
            )?;
            let state = match status.as_str() {
                "waiting" => "等待中",
                "mine" => "等我处理",
                _ => "进行中",
            };
            let mut seen = std::collections::HashSet::new();
            let names = titles
                .iter()
                .map(|t| line(t))
                .filter(|t| seen.insert(t.to_lowercase()))
                .collect::<Vec<_>>();
            let mut title = names.iter().take(3).cloned().collect::<Vec<_>>().join("、");
            if names.len() > 3 {
                title.push_str(&format!(" +{}", names.len() - 3));
            }
            let mut body = format!("跟进「{title}」 · {state}");
            let next = props.get("下一步").map(|s| line(s));
            if let Some(next) = &next {
                body.push_str(&format!("\n下一步 · {next}"));
            }
            let left = steps.iter().filter(|s| !s.done).collect::<Vec<_>>();
            if let Some(first) = left.first() {
                let first = line(&first.text);
                if next.as_ref() != Some(&first) {
                    body.push_str(&format!(
                        "\n清单还有 {} 项，第一项是「{}」。",
                        left.len(),
                        first
                    ));
                } else {
                    body.push_str(&format!("\n清单还有 {} 项。", left.len()));
                }
            }
            let children = tx.query_row(
                "SELECT count(*) FROM tasks WHERE parent=? AND archived=0 AND status!='done'",
                [task],
                |r| r.get::<_, i64>(0),
            )?;
            if children > 0 {
                body.push_str(&format!("\n还有 {children} 件子事项未完成。"))
            }
            if next.is_none() && left.is_empty() && children == 0 {
                body.push_str(match status.as_str() {
                    "waiting" => "\n建议核对是否已收到回复。",
                    "mine" => "\n建议确认下一步。",
                    _ => "\n建议核对进展和完成条件。",
                });
            }
            let repeated = tx
                .query_row(
                    "SELECT role='assistant' AND receipt IS NULL AND body=?1 AND
                 date(created,'unixepoch','localtime')=date('now','localtime')
                 FROM comments WHERE task=?2 ORDER BY id DESC LIMIT 1",
                    params![body, task],
                    |r| r.get::<_, bool>(0),
                )
                .optional()?
                .unwrap_or(false);
            if repeated {
                continue;
            }
            tx.execute(
                "INSERT INTO comments(task,role,body) VALUES(?,'assistant',?)",
                params![task, body],
            )?;
            changed(tx.execute(
                "UPDATE tasks SET revision=revision+1,updated=unixepoch() WHERE id=?",
                [task],
            )?)?;
            history(&tx, *task)?;
        }
        tx.commit()?;
        Ok(due.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn schedule(db: &Store, count: i64) {
        for _ in 0..count {
            db.apply(serde_json::from_value(json!({"kind":"date","title":"核对反馈","category":"跟进","task":1,"day":"2020-01-01","time":"09:00"})).unwrap()).unwrap();
        }
    }
    fn setup() -> Store {
        let db = Store::open(Path::new(":memory:")).unwrap();
        db.apply(serde_json::from_value(json!({"kind":"create","title":"内测"})).unwrap())
            .unwrap();
        db
    }
    #[test]
    fn backlog_coalesces_and_repeated_suggestions_do_not_bump_revisions() {
        let db = setup();
        schedule(&db, 40);
        assert_eq!(db.review_due().unwrap(), 1);
        assert_eq!(db.review_due().unwrap(), 0);
        schedule(&db, 1);
        db.review_due().unwrap();
        let w = db.read().unwrap();
        assert_eq!(w.comments.len(), 1);
        assert!(w.dates.iter().all(|d| d.acknowledged));
        assert_eq!(w.tasks[0].revision, 2);
        assert!(w.comments[0].body.contains("建议确认下一步"));
    }
    #[test]
    fn pause_preserves_both_dates_until_resumed() {
        let db = setup();
        schedule(&db, 1);
        db.apply(serde_json::from_value(json!({"kind":"date","title":"提醒","category":"提醒","task":1,"day":"2020-01-01","time":"09:00"})).unwrap()).unwrap();
        db.apply(Action::Comment {
            id: 1,
            revision: 1,
            body: "不用提醒我了".into(),
        })
        .unwrap();
        assert_eq!(db.review_due().unwrap(), 0);
        let w = db.read().unwrap();
        assert!(w.tasks[0].followup_paused);
        assert_eq!(w.comments.len(), 1);
        assert!(w.dates.iter().all(|d| !d.acknowledged));
        db.apply(Action::Followup {
            id: 1,
            revision: 2,
            paused: false,
        })
        .unwrap();
        assert_eq!(db.review_due().unwrap(), 1);
        assert!(db
            .read()
            .unwrap()
            .dates
            .iter()
            .all(|d| d.acknowledged == (d.kind == "跟进")));
    }
    #[test]
    fn failed_summary_rolls_back_acknowledgement_and_retries_once() {
        let db = setup();
        schedule(&db, 2);
        db.lock().unwrap().execute_batch("CREATE TRIGGER halt BEFORE INSERT ON comments BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
        assert!(db.review_due().is_err());
        assert!(db.read().unwrap().dates.iter().all(|d| !d.acknowledged));
        db.lock()
            .unwrap()
            .execute_batch("DROP TRIGGER halt")
            .unwrap();
        assert_eq!(db.review_due().unwrap(), 1);
        assert_eq!(db.review_due().unwrap(), 0);
    }

    #[test]
    fn numbered_chat_pauses_before_any_model_reply() {
        let db = setup();
        schedule(&db, 1);
        let id = db
            .apply(Action::Note {
                task: None,
                body: "U-001 不用提醒".into(),
            })
            .unwrap();
        assert!(db.read().unwrap().tasks[0].followup_paused);
        db.run(Input::Chat(id), |_| Ok(agent::empty_reply()))
            .unwrap();
        assert_eq!(db.review_due().unwrap(), 0);
        assert!(db.read().unwrap().comments.is_empty());
    }
}

#[cfg(test)]
mod regression;
