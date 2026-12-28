use super::*;
use rusqlite::OptionalExtension;

#[derive(Debug, Serialize)]
pub struct Pending {
    pub id: i64,
    pub lane: i64,
    pub input: i64,
    pub state: String,
    pub stage: String,
    pub source: String,
    pub attempt: i64,
}
#[derive(Clone, Copy)]
pub(crate) struct Lease {
    pub id: i64,
    pub attempt: i64,
    memory_version: i64,
}
pub(super) fn list(db: &Connection) -> Result<Vec<Pending>> {
    let mut stmt = db.prepare(
        "SELECT id,lane,input,state,stage,source,attempt FROM runs
        WHERE state IN ('queued','running','failed','interrupted')
        ORDER BY updated DESC,id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(Pending {
            id: r.get(0)?,
            lane: r.get(1)?,
            input: r.get(2)?,
            state: r.get(3)?,
            stage: r.get(4)?,
            source: r.get(5)?,
            attempt: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
impl Input {
    fn key(self) -> (i64, i64) {
        match self {
            Self::Chat(id) => (0, id),
            Self::Comment { task, id } => (task, id),
        }
    }
}
pub(super) fn enqueue(tx: &Connection, lane: i64, input: i64, schedule: bool) -> Result<()> {
    tx.execute("UPDATE runs SET state='obsolete',updated=unixepoch() WHERE lane=? AND input<? AND state IN ('queued','running','interrupted','failed')",params![lane,input])?;
    if schedule {
        tx.execute(
            "INSERT INTO runs(lane,input,state) VALUES(?,?,'queued')",
            params![lane, input],
        )?;
    }
    Ok(())
}
impl Store {
    pub fn pending(&self) -> Result<Vec<Pending>> {
        let guard = self.lock()?;
        list(&guard)
    }
    // Called once by the desktop process holding the data-directory lock.
    pub fn recover(&self) -> Result<usize> {
        self.lock()?.execute("UPDATE jobs SET state='interrupted',reason='上次执行中断，可能已计费',updated=unixepoch() WHERE state='running'",[])?;
        Ok(self.lock()?.execute("UPDATE runs SET state='interrupted',updated=unixepoch() WHERE state IN ('queued','running')",[])?)
    }
    pub(crate) fn claim(&self, input: Input, source: &str) -> Result<Lease> {
        let (lane, id) = input.key();
        let mut db = self.lock()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let eligible = if lane == 0 {
            tx.query_row("SELECT EXISTS(SELECT 1 FROM messages WHERE role='user' AND id=? AND id=(SELECT max(id) FROM messages) AND NOT EXISTS(SELECT 1 FROM receipts WHERE message=?))",params![id,id],|r|r.get::<_,bool>(0))?
        } else {
            tx.query_row("SELECT EXISTS(SELECT 1 FROM comments WHERE task=?1 AND id=?2 AND role='user' AND id=(SELECT max(id) FROM comments WHERE task=?1) AND NOT EXISTS(SELECT 1 FROM jobs WHERE input=?2) AND NOT EXISTS(SELECT 1 FROM receipts WHERE comment=?2))",params![lane,id],|r|r.get::<_,bool>(0))?
        };
        if !eligible {
            return Err(Error::Conflict);
        }
        let memory_version =
            tx.query_row("SELECT version FROM memory_clock WHERE id=1", [], |r| {
                r.get(0)
            })?;
        let lease=tx.query_row("INSERT INTO runs(lane,input,state,attempt,stage,source) VALUES(?,?,'running',1,'读取上下文',?)
            ON CONFLICT(lane,input) DO UPDATE SET state='running',stage='读取上下文',source=excluded.source,attempt=attempt+1,updated=unixepoch()
            WHERE state IN ('queued','failed','interrupted','stopped') RETURNING id,attempt",params![lane,id,source],|r|Ok(Lease{memory_version,id:r.get(0)?,attempt:r.get(1)?})).optional()?.ok_or(Error::Conflict)?;
        tx.commit()?;
        Ok(lease)
    }
    pub(crate) fn checkpoint(&self, lease: Lease, stage: &str) -> Result<()> {
        changed(self.lock()?.execute("UPDATE runs SET stage=?,updated=unixepoch() WHERE id=? AND attempt=? AND state='running' AND (SELECT version FROM memory_clock WHERE id=1)=?",params![stage,lease.id,lease.attempt,lease.memory_version])?)
    }
    pub(crate) fn fail_run(&self, lease: Lease, reason: &str) -> Result<()> {
        // Never persist raw provider output, paths or user text as diagnostics.
        let hint = if reason == Error::Schedule.to_string()
            || reason == Error::Conflict.to_string()
            || reason == Error::Duplicate.to_string()
        {
            reason
        } else if reason == Error::Invalid.to_string()
            || reason.contains("有效结论")
            || reason.contains("未按约定")
        {
            "返回的内容无法保存，请修改消息或重试。"
        } else if reason.contains("超时") {
            "请求超时，请检查连接后手动重试。"
        } else {
            "本次没有得到可用结果，请检查连接或重试。"
        };
        self.lock()?.execute("UPDATE runs SET state='failed',stage=?,updated=unixepoch() WHERE id=? AND attempt=? AND state='running'",params![hint,lease.id,lease.attempt])?;
        Ok(())
    }
}
pub(super) fn finish(tx: &Connection, lease: Lease) -> Result<()> {
    changed(tx.execute("UPDATE runs SET state='succeeded',stage='完成',updated=unixepoch() WHERE id=? AND attempt=? AND state='running'",params![lease.id,lease.attempt])?)
}
pub(super) fn stop(tx: &Connection, id: i64, attempt: i64) -> Result<i64> {
    changed(tx.execute("UPDATE runs SET state='stopped',updated=unixepoch() WHERE id=? AND attempt=? AND state IN ('queued','running','failed','interrupted')",params![id,attempt])?)?;
    Ok(id)
}
