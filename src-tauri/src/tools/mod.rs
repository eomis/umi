//! Task tools have a separate, interactive permission boundary. Neither model replies
//! nor scheduled work can approve an action. Only one preview is held in this process.
pub(crate) mod browse;
mod local;
pub(crate) mod project;
mod receipt;
pub(crate) use local::valid_draft;
mod remote;

use crate::Db;
use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::State;

const LIMIT: usize = 32 * 1024;
const TTL: Duration = Duration::from_secs(120);
const TIMEOUT: Duration = Duration::from_secs(30);
type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Error {
    Storage,
    Disabled,
    Invalid,
    Folder,
    File,
    Exists,
    Limit,
    Stale,
    Busy,
    Cancelled,
    Timeout,
    Command,
    Network,
    Protocol,
    Tool,
}
impl From<rusqlite::Error> for Error {
    fn from(_: rusqlite::Error) -> Self {
        Self::Storage
    }
}
impl From<crate::db::Error> for Error {
    fn from(_: crate::db::Error) -> Self {
        Self::Storage
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Grants {
    #[serde(skip)]
    anchor: Option<local::Identity>,
    root: String,
    read: bool,
    create: bool,
    count: bool,
    skill: bool,
    endpoint: String,
    allow: Vec<String>,
}

impl Grants {
    fn check(&mut self) -> Result<()> {
        if self.read || self.create || self.count || self.skill {
            self.anchor = Some(local::root(&self.root)?);
        } else if !self.root.is_empty() {
            return Err(Error::Folder);
        }
        if !self.endpoint.is_empty() {
            remote::endpoint(&self.endpoint)?;
        }
        if self.allow.len() > 32
            || self
                .allow
                .iter()
                .any(|name| self.endpoint.is_empty() || !remote::tool_name(name))
        {
            return Err(Error::Invalid);
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    Read {
        path: String,
    },
    Create {
        path: String,
        body: String,
        source: Option<i64>,
        #[serde(default)]
        language: receipt::Language,
    },
    Count {
        path: String,
    },
    Skill {
        path: String,
        model: String,
        agent: String,
        role: String,
        input: String,
    },
    List,
    Call {
        name: String,
        arguments: Value,
    },
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Command {
    Policy,
    Configure {
        revision: i64,
        grants: Grants,
    },
    History {
        task: i64,
    },
    Preview {
        task: i64,
        revision: i64,
        policy: i64,
        action: Action,
    },
    Approve {
        id: i64,
        ticket: String,
    },
    Cancel {
        id: i64,
    },
}

struct Plan {
    kind: &'static str,
    target: String,
    details: String,
    action: Action,
}

fn text(value: &str) -> Result<()> {
    if value.len() > LIMIT {
        return Err(Error::Limit);
    }
    if value.contains('\0') {
        return Err(Error::Invalid);
    }
    Ok(())
}

impl Plan {
    // Only the live preview contains paths, endpoints, credentials-free model
    // labels and inputs. A created file gets a basename once the write succeeds.
    fn history_target(&self) -> &str {
        match &self.action {
            Action::Call { name, .. } => name,
            _ => "",
        }
    }

    fn prepare(grants: &Grants, action: Action) -> Result<Self> {
        use Action::*;
        let (kind, target, details) = match &action {
            Read { path } if grants.read => ("read", local::target(grants, path)?, String::new()),
            Create { path, body, .. } if grants.create => {
                text(body)?;
                ("create", local::target(grants, path)?, body.clone())
            }
            Count { path } if grants.count => (
                "count",
                local::target(grants, path)?,
                local::COMMAND.to_owned(),
            ),
            Skill {
                path,
                model,
                agent,
                role,
                input,
            } if grants.skill => {
                let file = local::target(grants, path)?;
                if path.rsplit('/').next() != Some("SKILL.md")
                    || !remote::model_name(model)
                    || agent.is_empty()
                    || agent.chars().count() > 32
                    || agent.chars().any(char::is_control)
                    || role.chars().count() > 1000
                    || input.trim().is_empty()
                {
                    return Err(Error::Invalid);
                }
                text(input)?;
                text(role)?;
                // The dedicated Load & review action reads just this one file. Retain
                // the reviewed snapshot, never reread it or interpret shell directives.
                let skill = local::read(grants, path)?;
                if skill.trim().is_empty() {
                    return Err(Error::Invalid);
                }
                let payload = json!({"skill":skill,"agent":agent,"role":role,"input":input});
                (
                    "skill",
                    format!("{file} → {agent} · {model} · {}", remote::OLLAMA),
                    serde_json::to_string_pretty(&payload).map_err(|_| Error::Invalid)?,
                )
            }
            List if !grants.endpoint.is_empty() => {
                ("list", grants.endpoint.clone(), "tools/list".into())
            }
            Call { name, arguments }
                if !grants.endpoint.is_empty() && grants.allow.contains(name) =>
            {
                if !arguments.is_object() {
                    return Err(Error::Invalid);
                }
                let details =
                    serde_json::to_string_pretty(arguments).map_err(|_| Error::Invalid)?;
                text(&details)?;
                ("call", format!("{} · {name}", grants.endpoint), details)
            }
            _ => return Err(Error::Disabled),
        };
        Ok(Self {
            kind,
            target,
            details,
            action,
        })
    }
}

struct Pending {
    id: i64,
    ticket: String,
    expires: Instant,
    grants: Grants,
    plan: Plan,
}

#[derive(Default)]
struct Session {
    revision: i64,
    grants: Grants,
    pending: Option<Pending>,
}

#[derive(Clone)]
pub struct Tools {
    db: Db,
    session: Arc<Mutex<Session>>,
    // A cancelled HTTP request can still be waiting for a bounded socket read.
    // Keep the slot until it returns to prevent an unbounded pool of requests.
    slot: Arc<Mutex<()>>,
}

fn current(db: &Connection, task: i64, revision: i64) -> Result<()> {
    let valid: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM tasks WHERE id=? AND revision=? AND archived=0 AND status<>'done')", params![task, revision], |r| r.get(0))?;
    if !valid {
        return Err(Error::Stale);
    }
    Ok(())
}

fn history(db: &Connection, task: i64) -> Result<Value> {
    let mut stmt = db.prepare(
        "SELECT id,kind,CASE WHEN target NOT LIKE '%/%' AND instr(target,char(92))=0 THEN target ELSE '' END,
          state,reason,bytes,digest,updated FROM tool_runs WHERE task=? ORDER BY id DESC LIMIT 30")?;
    let rows = stmt.query_map([task], |r| {
        Ok(json!({
            "id":r.get::<_,i64>(0)?, "kind":r.get::<_,String>(1)?, "target":r.get::<_,String>(2)?,
            "state":r.get::<_,String>(3)?, "reason":r.get::<_,String>(4)?,
            "bytes":r.get::<_,Option<i64>>(5)?, "digest":r.get::<_,Option<String>>(6)?,
            "updated":r.get::<_,i64>(7)?
        }))
    })?;
    Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
}

impl Tools {
    // Restore replaces task IDs. Do not let an existing ticket or a previous
    // session's grants authorize an operation in the new database.
    pub(crate) fn restoring(
        &self,
        swap: impl FnOnce() -> std::result::Result<(), crate::db::backup::Failure>,
    ) -> std::result::Result<(), crate::db::backup::Failure> {
        use crate::db::backup::Failure;
        let _slot = self.slot.try_lock().map_err(|_| Failure::Busy)?;
        let mut session = self.session.lock().map_err(|_| Failure::Busy)?;
        swap()?;
        *session = Session {
            revision: session.revision + 1,
            ..Session::default()
        };
        Ok(())
    }

    pub fn new(db: Db) -> std::result::Result<Self, crate::db::Error> {
        db.lock()?.execute(
            "UPDATE tool_runs SET state='interrupted',updated=unixepoch() WHERE state IN ('preview','running')", [])?;
        Ok(Self {
            db,
            session: Arc::default(),
            slot: Arc::default(),
        })
    }

    fn dispatch(&self, command: Command) -> Result<Value> {
        match command {
            Command::Policy => {
                let session = self.session.lock().map_err(|_| Error::Storage)?;
                Ok(json!({"revision":session.revision,"grants":session.grants}))
            }
            Command::Configure {
                revision,
                mut grants,
            } => {
                grants.check()?;
                let mut session = self.session.lock().map_err(|_| Error::Storage)?;
                if session.revision != revision {
                    return Err(Error::Stale);
                }
                self.db.lock()?.execute("UPDATE tool_runs SET reason=CASE WHEN state='running' THEN 'stopped' ELSE '' END,state='cancelled',updated=unixepoch() WHERE state IN ('preview','running')", [])?;
                *session = Session {
                    revision: revision + 1,
                    grants,
                    pending: None,
                };
                Ok(json!({"revision":session.revision,"grants":session.grants}))
            }
            Command::History { task } => {
                let db = self.db.lock()?;
                history(&db, task)
            }
            Command::Preview {
                task,
                revision,
                policy: version,
                action,
            } => {
                let grants = {
                    let db = self.db.lock()?;
                    current(&db, task, revision)?;
                    drop(db);
                    let session = self.session.lock().map_err(|_| Error::Storage)?;
                    if session.revision != version {
                        return Err(Error::Stale);
                    }
                    session.grants.clone()
                };
                let plan = Plan::prepare(&grants, action)?;
                let mut session = self.session.lock().map_err(|_| Error::Storage)?;
                let mut db = self.db.lock()?;
                let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
                current(&tx, task, revision)?;
                if session.revision != version {
                    return Err(Error::Stale);
                }
                if let Action::Create { source, body, .. } = &plan.action {
                    receipt::source_exists(&tx, task, *source, body)?;
                }
                tx.execute("UPDATE tool_runs SET state='cancelled',updated=unixepoch() WHERE state='preview'", [])?;
                let (id,ticket):(i64,String) = tx.query_row(
                    "INSERT INTO tool_runs(task,revision,policy,kind,target,state) VALUES(?,?,?,?,?,'preview')
                     RETURNING id,hex(randomblob(16))",
                    params![task,revision,version,plan.kind,plan.history_target()], |r| Ok((r.get(0)?,r.get(1)?)))?;
                tx.commit()?;
                let source = match &plan.action {
                    Action::Create { source, .. } => *source,
                    _ => None,
                };
                let view = json!({"id":id,"ticket":ticket,"kind":plan.kind,"target":plan.target,"details":plan.details,"source":source});
                session.pending = Some(Pending {
                    id,
                    ticket,
                    expires: Instant::now() + TTL,
                    grants,
                    plan,
                });
                Ok(view)
            }
            Command::Cancel { id } => {
                let mut session = self.session.lock().map_err(|_| Error::Storage)?;
                if self.db.lock()?.execute(
                    "UPDATE tool_runs SET reason=CASE WHEN state='running' THEN 'stopped' ELSE '' END,state='cancelled',updated=unixepoch() WHERE id=? AND state IN ('preview','running')",
                    [id])? != 1 {
                    return Err(Error::Stale);
                }
                if session.pending.as_ref().is_some_and(|p| p.id == id) {
                    session.pending = None;
                }
                Ok(Value::Null)
            }
            Command::Approve { id, ticket } => self.approve(id, ticket),
        }
    }

    fn approve(&self, id: i64, ticket: String) -> Result<Value> {
        let _slot = self.slot.try_lock().map_err(|_| Error::Busy)?;
        let pending = {
            let mut session = self.session.lock().map_err(|_| Error::Storage)?;
            let preview = &mut session.pending;
            let saved = preview
                .as_ref()
                .filter(|p| p.id == id && p.ticket == ticket)
                .ok_or(Error::Stale)?;
            let db = self.db.lock()?;
            if Instant::now() >= saved.expires {
                db.execute("UPDATE tool_runs SET state='cancelled',updated=unixepoch() WHERE id=? AND state='preview'", [id])?;
                *preview = None;
                return Err(Error::Stale);
            }
            if db.execute(
                "UPDATE tool_runs SET state='running',updated=unixepoch() WHERE id=? AND state='preview'
                 AND EXISTS(SELECT 1 FROM tasks t WHERE t.id=tool_runs.task AND t.revision=tool_runs.revision AND t.archived=0 AND t.status<>'done')",
                [id])?!=1 {
                return Err(Error::Stale);
            }
            preview.take().ok_or(Error::Stale)?
        };
        let deadline = Instant::now() + TIMEOUT;
        let check = || {
            let db = self.db.lock()?;
            running(&db, id)?;
            remaining(deadline)
        };
        let plan = pending.plan;
        let grants = &pending.grants;
        // Serialize the short, exclusive-create commit with revocation. Holding
        // the DB lock across network requests or subprocesses would block Stop.
        if let Action::Create {
            path, body, source, ..
        } = &plan.action
        {
            let mut db = self.db.lock()?;
            running(&db, id)?;
            let result = (|| {
                let (task, revision) = db.query_row(
                    "SELECT task,revision FROM tool_runs WHERE id=?",
                    [id],
                    |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
                )?;
                current(&db, task, revision)?;
                receipt::source_exists(&db, task, *source, body)?;
                remaining(deadline)?;
                local::create(grants, path, body)
            })();
            if let Err(error) = result {
                finish(&db, id, Err(error))?;
                return Err(error);
            }
            return Ok(receipt::created(&mut db, id, &plan));
        }
        let result = (|| {
            check()?;
            match &plan.action {
                Action::Read { path } => local::read(grants, path),
                Action::Count { path } => local::count(local::read(grants, path)?, check),
                Action::List => remote::mcp(&grants.endpoint, None, check),
                Action::Call { name, arguments } => {
                    remote::mcp(&grants.endpoint, Some((name, arguments)), check)
                }
                Action::Skill { model, .. } => {
                    remote::skill(remote::OLLAMA, model, &plan.details, check()?)
                }
                Action::Create { .. } => unreachable!(),
            }
        })()
        .and_then(|output| {
            remaining(deadline)?;
            text(&output)?;
            Ok(output)
        });
        let db = self.db.lock()?;
        finish(&db, id, result.as_ref().map(|_| None).map_err(|e| *e))?;
        Ok(json!(result?))
    }
}

fn remaining(deadline: Instant) -> Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .ok_or(Error::Timeout)
}
fn running(db: &Connection, id: i64) -> Result<()> {
    if !db.query_row(
        "SELECT state='running' FROM tool_runs WHERE id=?",
        [id],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(Error::Cancelled);
    }
    Ok(())
}
// Only newly created files need durable evidence of their contents.
fn finish(db: &Connection, id: i64, result: Result<Option<&str>>) -> Result<()> {
    let (state, reason, bytes, digest) = match result {
        Ok(None) => ("succeeded", String::new(), None, None),
        Ok(Some(body)) => (
            "succeeded",
            String::new(),
            Some(body.len()),
            Some(
                Sha256::digest(body)
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>(),
            ),
        ),
        Err(error) => (
            "failed",
            json!(error).as_str().unwrap_or("invalid").to_owned(),
            None,
            None,
        ),
    };
    if db.execute(
        "UPDATE tool_runs SET state=?,reason=?,bytes=?,digest=?,updated=unixepoch()
        WHERE id=? AND state='running'",
        params![state, reason, bytes, digest, id],
    )? != 1
    {
        return Err(Error::Cancelled);
    }
    Ok(())
}

#[tauri::command]
pub async fn tool_command(
    tools: State<'_, Tools>,
    command: Command,
) -> std::result::Result<Value, String> {
    let tools = tools.inner().clone();
    tauri::async_runtime::spawn_blocking(move || tools.dispatch(command))
        .await
        .map_err(|_| "storage".to_string())?
        .map_err(|e| json!(e).as_str().unwrap_or("storage").to_owned())
}

#[cfg(test)]
#[test]
fn successful_restore_invalidates_existing_policy() {
    let store = Arc::new(crate::db::Store::open(std::path::Path::new(":memory:")).unwrap());
    let tools = Tools::new(store).unwrap();
    tools.session.lock().unwrap().grants.read = true;
    assert!(tools
        .restoring(|| Err(crate::db::backup::Failure::Changed))
        .is_err());
    assert!(tools.session.lock().unwrap().grants.read);
    let slot = tools.slot.lock().unwrap();
    assert!(tools.restoring(|| Ok(())).is_err());
    drop(slot);
    tools.restoring(|| Ok(())).unwrap();
    let session = tools.session.lock().unwrap();
    assert!(!session.grants.read);
    assert_eq!(session.revision, 1);
}

#[cfg(test)]
mod tests;
