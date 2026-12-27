// Local, deterministic check-ins. No provider call, no state promotion.
// Only process explicit follow-up appointments, never ordinary events.
use super::*;
impl Store {
    pub fn review_due(&self) -> Result<usize> {
        let mut db = self.lock()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let due = {
            let mut stmt = tx.prepare(
                "SELECT d.id,t.id,d.title,t.status,t.properties,t.checklist
       FROM dates d JOIN tasks t ON t.id=d.task
       WHERE d.kind='跟进' AND d.acknowledged=0 AND t.archived=0 AND t.status!='done'
       AND d.day||' '||d.time<=strftime('%Y-%m-%d %H:%M','now','localtime')
       AND NOT EXISTS (SELECT 1 FROM runs r WHERE (r.lane=t.id OR r.lane=0) AND
        (r.state IN ('queued','running') OR (r.lane=t.id AND r.state IN ('failed','interrupted'))))
       ORDER BY d.day,d.time,d.id LIMIT 32",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    decode::<Properties>(r, 4)?,
                    decode::<Vec<Check>>(r, 5)?,
                ))
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        for (date, task, title, status, props, steps) in &due {
            let state = match status.as_str() {
                "waiting" => "等待中",
                "mine" => "等我处理",
                _ => "进行中",
            };
            let mut body = format!("跟进「{title}」 · {state}");
            if let Some(next) = props.get("下一步") {
                body.push_str(&format!("\n下一步 · {next}"))
            }
            let mut left = steps.iter().filter(|s| !s.done);
            if let Some(first) = left.next() {
                body.push_str(&format!(
                    "\n清单还有 {} 项，第一项是「{}」。",
                    1 + left.count(),
                    first.text
                ))
            }
            let children = tx.query_row(
                "SELECT count(*) FROM tasks WHERE parent=? AND archived=0 AND status!='done'",
                [task],
                |r| r.get::<_, i64>(0),
            )?;
            if children > 0 {
                body.push_str(&format!("\n还有 {children} 件子事项未完成。"))
            }
            changed(tx.execute(
                "UPDATE dates SET acknowledged=1 WHERE id=? AND acknowledged=0",
                [date],
            )?)?;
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
