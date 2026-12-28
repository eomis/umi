mod agent;
pub(crate) mod backup;
mod followup;
pub(crate) mod jobs;
mod library;
mod memory;
mod runs;
pub use agent::{hesitant, inspect_target, schema, valid_delegation, Draft, Input};
pub(crate) use runs::Lease;
pub use runs::Pending;
use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::Mutex};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("请先在提醒与进展中处理该事项的上一次请求。")]
    JobPending,
    #[error("请检查所选连接或 Agent 是否可用。")]
    JobTarget,
    #[error("最多保留三条始终使用的记忆。请先将其中一条改为按需使用。")]
    ProfileLimit,
    #[error("这条记忆已经保存。")]
    MemoryDuplicate,
    #[error("请检查内容长度和填写格式。")]
    Invalid,
    #[error("没能确认日程时间，未保存更改。请写明日期和时间后重试。")]
    Schedule,
    #[error("记录已变化，未覆盖新内容。请刷新后再试。")]
    Conflict,
    #[error("此消息已有关联事项。")]
    Duplicate,
    #[error("数据来自较新的 umi，请更新后再打开。")]
    Newer,
    #[error("本地数据库无法读写，请检查目录权限和剩余空间。")]
    Sql(#[from] rusqlite::Error),
    #[error("本地存储暂时不可用。")]
    Busy,
}
type Result<T> = std::result::Result<T, Error>;
pub(crate) const SCHEMA: i64 = 10;
pub struct Store(Mutex<Connection>, Mutex<std::collections::HashSet<i64>>);
#[derive(Deserialize, Debug)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    Learning {
        enabled: bool,
    },
    DismissPattern {
        id: i64,
    },
    Stop {
        id: i64,
        attempt: i64,
    },
    Followup {
        id: i64,
        revision: i64,
        paused: bool,
    },
    Acknowledge {
        id: i64,
        day: String,
        time: String,
    },
    Create {
        title: String,
        status: Option<String>,
        source: Option<i64>,
        space: Option<i64>,
        description: Option<String>,
        parent: Option<i64>,
    },
    Edit {
        id: i64,
        revision: i64,
        title: String,
        status: String,
        space: Option<i64>,
        description: Option<String>,
        properties: Option<Properties>,
        checklist: Option<Vec<Check>>,
        pinned: Option<bool>,
        archived: Option<bool>,
    },
    Comment {
        id: i64,
        revision: i64,
        body: String,
    },
    Note {
        body: String,
        task: Option<i64>,
    },
    Space {
        id: Option<i64>,
        name: String,
    },
    Date {
        id: Option<i64>,
        title: String,
        day: String,
        time: String,
        category: String,
        task: Option<i64>,
    },
    ImportCalendar {
        events: Vec<library::Event>,
    },
    Document {
        image: Option<String>,
        title: String,
        body: String,
        category: String,
        task: Option<i64>,
    },
    Memory {
        category: Option<String>,
        usage: Option<String>,
        id: Option<i64>,
        body: String,
    },
    Remove {
        entity: String,
        id: i64,
    },
    Undo {
        id: i64,
    },
}
type Properties = std::collections::BTreeMap<String, String>;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    text: String,
    done: bool,
}
#[derive(Debug, Serialize)]
pub struct Task {
    pub properties: Properties,
    pub checklist: Vec<Check>,
    pub id: i64,
    pub title: String,
    pub status: String,
    pub revision: i64,
    pub source: Option<i64>,
    pub updated: i64,
    pub space: Option<i64>,
    pub description: String,
    pub pinned: bool,
    pub archived: bool,
    #[serde(rename = "followupPaused")]
    pub followup_paused: bool,
    pub parent: Option<i64>,
}
#[derive(Debug, Serialize)]
pub struct Run {
    #[serde(skip_serializing_if = "Option::is_none")]
    overview: Option<agent::overview::Overview>,
    date: Option<i64>,
    document: Option<i64>,
    source: String,
    elapsed: i64,
    input: i64,
    outcome: String,
}
fn run_info(row: &rusqlite::Row<'_>) -> rusqlite::Result<Option<Run>> {
    let Some(source) = row.get(7)? else {
        return Ok(None);
    };
    // Older count-only receipts have no snapshot. Never substitute live rows.
    let overview = row
        .get::<_, Option<String>>(13)?
        .and_then(|s| serde_json::from_str(&s).ok());
    Ok(Some(Run {
        overview,
        source,
        elapsed: row.get(8)?,
        input: row.get(9)?,
        outcome: row.get(10)?,
        document: row.get(11)?,
        date: row.get(12)?,
    }))
}
#[derive(Debug, Serialize)]
pub struct Comment {
    pub run: Option<Run>,
    pub receipt: Option<i64>,
    pub undone: bool,
    pub role: String,
    pub id: i64,
    pub task: i64,
    pub body: String,
    pub created: i64,
}
#[derive(Debug, Serialize)]
pub struct Message {
    pub run: Option<Run>,
    pub task: Option<i64>,
    pub receipt: Option<i64>,
    pub undone: bool,
    pub id: i64,
    pub role: String,
    pub body: String,
    pub created: i64,
}
#[derive(Debug, Serialize)]
pub struct Space {
    id: i64,
    name: String,
}
#[derive(Debug, Serialize)]
pub struct Date {
    uid: Option<String>,
    acknowledged: bool,
    id: i64,
    title: String,
    day: String,
    time: String,
    kind: String,
    task: Option<i64>,
}
#[derive(Debug, Serialize)]
pub struct Document {
    image: bool,
    id: i64,
    title: String,
    body: String,
    kind: String,
    task: Option<i64>,
    created: i64,
}
#[derive(Debug, Serialize)]
pub struct Memory {
    evidence: Vec<i64>,
    category: String,
    usage: String,
    id: i64,
    body: String,
    message: Option<i64>,
}
#[derive(Debug, Serialize)]
pub struct Workspace {
    review: agent::overview::Review,
    learning: bool,
    patterns: Vec<memory::Pattern>,
    pub pending: Vec<runs::Pending>,
    pub jobs: Vec<jobs::Job>,
    #[serde(skip)]
    retired: Vec<i64>,
    #[serde(skip)]
    memory_version: i64,
    spaces: Vec<Space>,
    dates: Vec<Date>,
    docs: Vec<Document>,
    memories: Vec<Memory>,
    pub tasks: Vec<Task>,
    pub comments: Vec<Comment>,
    pub messages: Vec<Message>,
}
pub fn validate(input: &str, max: usize) -> Result<&str> {
    let value = input.trim();
    if value.is_empty() || value.contains('\0') || value.chars().count() > max {
        return Err(Error::Invalid);
    }
    Ok(value)
}
fn changed(rows: usize) -> Result<()> {
    if rows == 1 {
        Ok(())
    } else {
        Err(Error::Conflict)
    }
}
fn decode<T: serde::de::DeserializeOwned>(
    r: &rusqlite::Row<'_>,
    idx: usize,
) -> rusqlite::Result<T> {
    serde_json::from_str(&r.get::<_, String>(idx)?).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(idx, rusqlite::types::Type::Text, Box::new(error))
    })
}
fn encode<T: Serialize>(field: Option<T>) -> Result<Option<String>> {
    field
        .map(|v| serde_json::to_string(&v).map_err(|_| Error::Invalid))
        .transpose()
}
fn history(tx: &Connection, key: i64) -> Result<()> {
    tx.execute("INSERT INTO history(task,revision,title,status) SELECT id,revision,title,status FROM tasks WHERE id=?",[key])?;
    Ok(())
}
// Keep numeric IDs for ordinary IPC writes. Calendar imports report the committed batch.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum WriteResult {
    Id(i64),
    Calendar { count: i64, first: Option<String> },
}
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let mut db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(3))?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;",
        )?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        Self::migrate(&tx, SCHEMA)?;
        memory::expire(&tx)?;
        tx.commit()?;
        Ok(Self(Mutex::new(db), Mutex::default()))
    }
    // Backup validation also builds older, trusted schemas in memory.
    pub(crate) fn migrate(tx: &Connection, target: i64) -> Result<()> {
        let current: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if current > target || target > SCHEMA {
            return Err(Error::Newer);
        }
        for version in current + 1..=target {
            match version {
                1 => tx.execute_batch(include_str!("../migrations/001.sql"))?,
                2 => tx.execute_batch(include_str!("../migrations/002.sql"))?,
                3 => tx.execute_batch(include_str!("../migrations/003.sql"))?,
                4 => memory::migrate(tx)?,
                5 => tx.execute_batch(include_str!("../migrations/005.sql"))?,
                6 => tx.execute_batch(include_str!("../migrations/006.sql"))?,
                7 => tx.execute_batch(include_str!("../migrations/007.sql"))?,
                8 => tx.execute_batch(include_str!("../migrations/008.sql"))?,
                9 => tx.execute_batch(include_str!("../migrations/009.sql"))?,
                10 => {
                    tx.execute_batch(include_str!("../migrations/010.sql"))?;
                    if current == 9 {
                        followup::migrate_v9(tx)?;
                    }
                }
                _ => return Err(Error::Newer),
            }
        }
        Ok(())
    }
    pub(crate) fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>> {
        self.0.lock().map_err(|_| Error::Busy)
    }
    pub fn read(&self) -> Result<Workspace> {
        let mut db = self.lock()?;
        let tx = db.transaction()?;
        let workspace = Self::read_snapshot(&tx)?;
        tx.commit()?;
        Ok(workspace)
    }
    fn read_snapshot(tx: &Connection) -> Result<Workspace> {
        fn rows<T>(
            tx: &Connection,
            sql: &str,
            read: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
        ) -> rusqlite::Result<Vec<T>> {
            tx.prepare(sql)?.query_map([], read)?.collect()
        }
        let workspace = Workspace {
          review:agent::overview::rank(tx)?,
          learning:tx.query_row("SELECT learning FROM memory_clock WHERE id=1",[],|r|r.get(0))?,
          patterns: memory::patterns(tx)?,

          memory_version:tx.query_row("SELECT version FROM memory_clock WHERE id=1",[],|r|r.get(0))?,
          retired:rows(tx,"SELECT message FROM retired_sources UNION SELECT message FROM observations WHERE day<date('now','localtime','-89 days')",|r|r.get(0))?,
          pending:runs::list(tx)?,jobs:jobs::list(tx)?,
            tasks: rows(
                tx,
                "SELECT id,title,status,revision,source,updated,space,description,pinned,archived,parent,properties,checklist,followup_paused
                    FROM tasks
                    ORDER BY updated DESC,id DESC",
                |r| {
                    Ok(Task {
                        properties:decode(r,11)?,
                        checklist:decode(r,12)?,
                        id:r.get(0)?,
                        title:r.get(1)?,
                        status:r.get(2)?,
                        revision:r.get(3)?,
                        source:r.get(4)?,
                        updated:r.get(5)?,
                        space:r.get(6)?,
                        description:r.get(7)?,
                        pinned:r.get(8)?,
                        archived:r.get(9)?,
                        followup_paused:r.get(13)?,
                        parent:r.get(10)?,
                    })
                },
            )?,
            messages: rows(
                tx,
                "SELECT m.id,m.role,m.body,m.created,m.task,CASE WHEN r.document IS NULL AND r.date_stale=0 AND (r.revision>0 OR r.date_id IS NOT NULL) THEN m.receipt END,coalesce(r.undone,0),r.source,r.elapsed,coalesce(r.message,r.comment),r.outcome,r.document,r.date_id,
                    CASE WHEN r.outcome='待办概览' AND json_valid(r.prior_fields) THEN json_extract(r.prior_fields,'$.overview') END
                    FROM messages m LEFT JOIN receipts r ON r.id=m.receipt
                    ORDER BY m.id",
                |r| {
                    Ok(Message {
                        run:run_info(r)?,
                        id:r.get(0)?,
                        role:r.get(1)?,
                        body:r.get(2)?,
                        created:r.get(3)?,
                        task:r.get(4)?,
                        receipt:r.get(5)?,
                        undone:r.get(6)?,
                    })
                },
            )?,
            comments: rows(
                tx,
                "SELECT c.id,c.task,c.body,c.created,c.role,CASE WHEN r.document IS NULL AND r.date_stale=0 AND (r.revision>0 OR r.date_id IS NOT NULL) THEN c.receipt END,coalesce(r.undone,0),r.source,r.elapsed,coalesce(r.message,r.comment),r.outcome,r.document,r.date_id,NULL
                    FROM comments c LEFT JOIN receipts r ON r.id=c.receipt
                    ORDER BY c.id",
                |r| {
                    Ok(Comment {
                        run:run_info(r)?,
                        receipt:r.get(5)?,
                        undone:r.get(6)?,
                        id:r.get(0)?,
                        task:r.get(1)?,
                        body:r.get(2)?,
                        created:r.get(3)?,
                        role:r.get(4)?,
                    })
                },
            )?,
            spaces: rows(
                tx,
                "SELECT id,name
                    FROM spaces
                    ORDER BY id",
                |r| {
                    Ok(Space {
                        id:r.get(0)?,
                        name:r.get(1)?,
                    })
                },
            )?,
            dates: rows(
                tx,
                "SELECT id,title,day,time,kind,task,acknowledged,uid
                    FROM dates
                    ORDER BY day,time,id",
                |r| {
                    Ok(Date {uid:r.get(7)?,acknowledged:r.get(6)?,
                        id:r.get(0)?,
                        title:r.get(1)?,
                        day:r.get(2)?,
                        time:r.get(3)?,
                        kind:r.get(4)?,
                        task:r.get(5)?,
                    })
                },
            )?,
            docs: rows(
                tx,
                "SELECT id,title,body,kind,task,created,EXISTS(SELECT 1 FROM attachments WHERE document=docs.id)
                    FROM docs
                    ORDER BY id DESC",
                |r| {
                    Ok(Document {image:r.get(6)?,
                        id:r.get(0)?,
                        title:r.get(1)?,
                        body:r.get(2)?,
                        kind:r.get(3)?,
                        task:r.get(4)?,
                        created:r.get(5)?,
                    })
                },
            )?,
            memories: rows(
                tx,
                "SELECT id,body,message,usage,category,evidence
                    FROM memories
                    ORDER BY id DESC",
                |r| {
                    Ok(Memory {evidence:decode(r,5)?,category:r.get(4)?,usage:r.get(3)?,
                        id:r.get(0)?,
                        body:r.get(1)?,
                        message:r.get(2)?,
                    })
                },
            )?,
        };
        Ok(workspace)
    }
    #[cfg(test)]
    pub fn apply(&self, action: Action) -> Result<i64> {
        self.record(action, false)
    }
    #[cfg(test)]
    fn record(&self, action: Action, schedule: bool) -> Result<i64> {
        match self.write(action, schedule)? {
            WriteResult::Id(id) => Ok(id),
            WriteResult::Calendar { count, .. } => Ok(count),
        }
    }
    pub fn write(&self, action: Action, schedule: bool) -> Result<WriteResult> {
        let mut db = self.lock()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let key = match action {
            Action::Stop { id, attempt } => runs::stop(&tx, id, attempt)?,
            Action::Followup {
                id,
                revision,
                paused,
            } => {
                changed(tx.execute(
                    "UPDATE tasks SET followup_paused=?,revision=revision+1,updated=unixepoch()
                     WHERE id=? AND revision=? AND archived=0 AND followup_paused<>?",
                    params![paused, id, revision, paused],
                )?)?;
                history(&tx, id)?;
                id
            }
            Action::Acknowledge { id, day, time } => {
                changed(tx.execute(
                    "UPDATE dates SET acknowledged=1 WHERE id=? AND day=? AND time=?
                     AND (kind!='跟进' OR NOT EXISTS(
                       SELECT 1 FROM tasks WHERE tasks.id=dates.task AND followup_paused=1))",
                    params![id, day, time],
                )?)?;
                id
            }
            Action::Undo { id } => agent::undo(&tx, id)?,
            Action::Note { body, task } => {
                tx.execute(
                    "INSERT INTO messages(role,body,task) VALUES('user',?,?)",
                    params![validate(&body, 8000)?, task],
                )?;
                let id = tx.last_insert_rowid();
                followup::record(&tx, &body, task, false)?;
                runs::enqueue(&tx, 0, id, schedule)?;
                id
            }
            Action::Space { id, name } => {
                let name = validate(&name, 80)?;
                if tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM spaces WHERE name=? AND id<>?)",
                    params![name, id.unwrap_or(0)],
                    |r| r.get::<_, bool>(0),
                )? {
                    return Err(Error::Invalid);
                }
                if let Some(id) = id {
                    changed(tx.execute("UPDATE spaces SET name=? WHERE id=?", params![name, id])?)?;
                    id
                } else {
                    tx.execute("INSERT INTO spaces(name) VALUES(?)", [name])?;
                    tx.last_insert_rowid()
                }
            }
            Action::Learning { enabled } => {
                tx.execute(
                    "UPDATE memory_clock SET learning=?,version=version+1 WHERE id=1",
                    [enabled],
                )?;
                1
            }
            Action::DismissPattern { id } => {
                memory::dismiss(&tx, id)?;
                id
            }
            Action::Memory {
                id,
                body,
                usage,
                category,
            } => memory::edit(&tx, id, &body, usage, category)?,
            Action::Remove { entity, id } => {
                let sql = match entity.as_str() {
                    "date" => "DELETE FROM dates WHERE id=?",
                    "memory" => "DELETE FROM memories WHERE id=?",
                    _ => return Err(Error::Invalid),
                };
                changed(tx.execute(sql, [id])?)?;
                id
            }
            Action::Date {
                id,
                title,
                day,
                time,
                category,
                task,
            } => {
                let title = validate(&title, 180)?;
                let kind = validate(&category, 20)?;
                if day.len() != 10
                    || time.len() != 5
                    || time.as_str() >= "24:00"
                    || !tx.query_row(
                        "SELECT coalesce(date(julianday(?1))=?1 AND strftime('%H:%M',?2)=?2,0)",
                        params![day, time],
                        |r| r.get::<_, bool>(0),
                    )?
                {
                    return Err(Error::Invalid);
                }
                if let Some(id) = id {
                    changed(tx.execute(
                        "UPDATE dates SET title=?,day=?,time=?,kind=?,task=? WHERE id=?",
                        params![title, day, time, kind, task, id],
                    )?)?;
                    id
                } else {
                    tx.execute(
                        "INSERT INTO dates(title,day,time,kind,task) VALUES(?,?,?,?,?)",
                        params![title, day, time, kind, task],
                    )?;
                    tx.last_insert_rowid()
                }
            }
            Action::ImportCalendar { events } => {
                let result = library::import(&tx, events)?;
                tx.commit()?;
                return Ok(result);
            }
            Action::Document {
                image,
                title,
                body,
                category,
                task,
            } => {
                tx.execute(
                    "INSERT INTO docs(title,body,kind,task) VALUES(?,?,?,?)",
                    params![
                        validate(&title, 180)?,
                        validate(&body, 200000)?,
                        validate(&category, 30)?,
                        task
                    ],
                )?;
                let id = tx.last_insert_rowid();
                if let Some(image) = image {
                    library::attach(&tx, id, image)?;
                }
                id
            }
            Action::Create {
                title,
                status,
                source,
                description,
                space,
                parent,
            } => {
                if let Some(id) = source {
                    if tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM tasks WHERE source=?)",
                        [id],
                        |r| r.get::<_, bool>(0),
                    )? {
                        return Err(Error::Duplicate);
                    }
                }
                let description = description.unwrap_or_default();
                if !description.is_empty() {
                    validate(&description, 8000)?;
                }
                let status = status.as_deref().unwrap_or("mine");
                if !matches!(status, "mine" | "waiting" | "active" | "done") {
                    return Err(Error::Invalid);
                }
                tx.execute("INSERT INTO tasks(title,status,source,description,space,parent) VALUES(?,?,?,?,nullif(?,0),?)",params![validate(&title,180)?,status,source,description,space,parent])?;
                let id = tx.last_insert_rowid();
                history(&tx, id)?;
                id
            }
            Action::Edit {
                id,
                revision,
                title,
                status,
                description,
                pinned,
                properties,
                checklist,
                archived,
                space,
            } => {
                if !matches!(status.as_str(), "mine" | "active" | "waiting" | "done") {
                    return Err(Error::Invalid);
                }
                if let Some(ref value) = description {
                    if !value.is_empty() {
                        validate(value, 8000)?;
                    }
                }
                if let Some(fields) = &properties {
                    if fields.len() > 40 {
                        return Err(Error::Invalid);
                    }
                    for (key, value) in fields {
                        validate(key, 60)?;
                        validate(value, 500)?;
                    }
                }
                if let Some(items) = &checklist {
                    if items.len() > 200 {
                        return Err(Error::Invalid);
                    }
                    for item in items {
                        validate(&item.text, 500)?;
                    }
                }
                changed(tx.execute(
                    "UPDATE tasks SET title=?,status=?,description=coalesce(?,description),
                     pinned=coalesce(?,pinned),archived=coalesce(?,archived),space=nullif(coalesce(?,space),0),
                     properties=coalesce(?,properties),checklist=coalesce(?,checklist),
                     revision=revision+1,updated=unixepoch() WHERE id=? AND revision=?",
                    params![validate(&title,180)?,status,description,pinned,archived,space,encode(properties)?,encode(checklist)?,id,revision]
                )?)?;
                history(&tx, id)?;
                id
            }
            Action::Comment { id, revision, body } => {
                changed(tx.execute("UPDATE tasks SET revision=revision+1,updated=unixepoch() WHERE id=? AND revision=?",params![id,revision])?)?;
                tx.execute(
                    "INSERT INTO comments(task,body) VALUES(?,?)",
                    params![id, validate(&body, 8000)?],
                )?;
                let comment = tx.last_insert_rowid();
                followup::record(&tx, &body, Some(id), true)?;
                runs::enqueue(&tx, id, comment, schedule)?;
                history(&tx, id)?;
                comment
            }
        };
        tx.commit()?;
        Ok(WriteResult::Id(key))
    }
}
#[cfg(test)]
mod tests;

#[cfg(test)]
mod flows;

#[cfg(test)]
mod lifecycle;
