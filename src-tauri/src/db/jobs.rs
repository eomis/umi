//! Explicit one-shot work. Never replay an ambiguous provider call after a crash.
use super::*;
use crate::{harness::Request, provider::Provider, team::Worker};
use rusqlite::OptionalExtension;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[derive(Deserialize, Default)]
pub struct Config {
    main: Option<Provider>,
    workers: Vec<Worker>,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Command {
    Submit {
        task: i64,
        revision: i64,
        body: String,
        agent: String,
        due: Option<i64>,
    },
    Cancel {
        id: i64,
        attempt: i64,
    },
    Retry {
        id: i64,
        attempt: i64,
    },
    Accept {
        id: i64,
        attempt: i64,
    },
}
#[derive(Serialize, Debug)]
pub struct Job {
    pub id: i64,
    pub task: i64,
    pub input: i64,
    pub agent: String,
    pub due: i64,
    pub state: String,
    pub attempt: i64,
    pub reason: String,
    pub preview: Option<String>,
}
struct Target {
    provider: Provider,
    instructions: String,
    resume: bool,
    binding: Vec<u8>,
}
impl Config {
    fn target(&self, name: &str) -> Option<Target> {
        let (provider, instructions, resume) = if name.is_empty() {
            (
                self.main.clone()?,
                "根据当前事项和本次要求生成一份可直接使用的文字资料。".to_string(),
                false,
            )
        } else {
            let mut matching = self.workers.iter().filter(|w| w.enabled && w.name == name);
            let w = matching.next()?;
            if matching.next().is_some()
                || validate(name, 32).is_err()
                || validate(&w.prompt, 1000).is_err()
            {
                return None;
            }
            (w.provider.clone(), w.prompt.clone(), w.resume)
        };
        let signature = serde_json::to_vec(&(name, &provider, &instructions, resume)).ok()?;
        let binding = Sha256::digest(signature).to_vec();
        Some(Target {
            provider,
            instructions,
            resume,
            binding,
        })
    }
}
pub(super) fn list(db: &Connection) -> Result<Vec<Job>> {
    let mut s = db.prepare(
        "SELECT id,task,input,agent,due,state,attempt,reason,
 CASE WHEN state='prepared' AND reason!='' THEN json_extract(result,'$.body') END FROM jobs
 ORDER BY due,id",
    )?;
    let rows = s.query_map([], |r| {
        Ok(Job {
            id: r.get(0)?,
            task: r.get(1)?,
            input: r.get(2)?,
            agent: r.get(3)?,
            due: r.get(4)?,
            state: r.get(5)?,
            attempt: r.get(6)?,
            reason: r.get(7)?,
            preview: r.get(8)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
fn occupied(db: &Connection, task: i64) -> Result<bool> {
    Ok(db.query_row("SELECT EXISTS(SELECT 1 FROM runs WHERE lane=? AND state IN ('queued','running','interrupted','failed'))",[task],|r|r.get(0))?)
}
#[derive(Serialize, Deserialize)]
struct Artifact {
    title: String,
    body: String,
    source: String,
    elapsed: i64,
}
struct Claim {
    id: i64,
    attempt: i64,
    target: Target,
    context: Value,
}
enum Step {
    Idle,
    Changed,
    Call(Claim),
}
impl Store {
    pub fn job_command(&self, cmd: Command, config: &Config) -> Result<()> {
        let mut db = self.lock()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        match cmd {
            Command::Submit {
                task,
                revision,
                body,
                agent,
                due,
            } => {
                let target = config.target(&agent).ok_or(Error::JobTarget)?;
                if occupied(&tx, task)? {
                    return Err(Error::JobPending);
                }
                let now: i64 = tx.query_row("SELECT unixepoch()", [], |r| r.get(0))?;
                let due = due.unwrap_or(now);
                if due < now || due > 253402300799 {
                    return Err(Error::Invalid);
                }
                changed(tx.execute("UPDATE tasks SET revision=revision+1,updated=unixepoch() WHERE id=? AND revision=? AND archived=0 AND status!='done'",params![task,revision])?)?;
                tx.execute(
                    "INSERT INTO comments(task,body) VALUES(?,?)",
                    params![task, validate(&body, 8000)?],
                )?;
                tx.execute("INSERT INTO jobs(task,input,agent,binding,due,state) VALUES(?,?,?,?,?,'queued')",params![task,tx.last_insert_rowid(),agent,target.binding,due])?;
                history(&tx, task)?;
            }
            Command::Cancel { id, attempt } => {
                changed(tx.execute("UPDATE jobs SET state='cancelled',result=NULL,reason='',updated=unixepoch() WHERE id=? AND attempt=? AND state NOT IN ('cancelled','succeeded')",params![id,attempt])?)?;
            }
            Command::Retry { id, attempt } => {
                let name: String =
                    tx.query_row("SELECT agent FROM jobs WHERE id=?", [id], |r| r.get(0))?;
                let target = config.target(&name).ok_or(Error::JobTarget)?;
                changed(tx.execute("UPDATE jobs SET state='queued',due=unixepoch(),updated=unixepoch(),reason='',binding=? WHERE id=? AND attempt=? AND state IN ('paused','failed','interrupted')",params![target.binding,id,attempt])?)?;
            }
            Command::Accept { id, attempt } => publish(&tx, id, attempt, true)?,
        }
        tx.commit()?;
        Ok(())
    }

    fn next_job(&self, config: &Config) -> Result<Step> {
        let mut db = self.lock()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row = tx.query_row(
 "SELECT j.id,j.attempt,j.task,j.agent,j.binding,j.due<unixepoch()-86400,j.state,j.input
 FROM jobs j JOIN tasks t ON t.id=j.task WHERE t.archived=0 AND t.status!='done'
 AND ((j.state='prepared' AND j.reason='') OR (j.state='queued' AND j.due<=unixepoch()))
 AND NOT EXISTS(SELECT 1 FROM runs WHERE lane=j.task AND state IN ('queued','running','failed','interrupted'))
 AND NOT EXISTS(SELECT 1 FROM jobs other WHERE other.task=j.task AND (other.state='running' OR (other.state='prepared' AND other.id!=j.id)))
 ORDER BY j.state='prepared' DESC,j.due,j.id LIMIT 1",
 [],|r|{
    Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?,
      r.get::<_,String>(3)?,r.get::<_,Vec<u8>>(4)?,r.get::<_,bool>(5)?,
      r.get::<_,String>(6)?,r.get::<_,i64>(7)?))
 }).optional()?;
        let Some((id, attempt, task, name, binding, late, state, input)) = row else {
            return Ok(Step::Idle);
        };
        if state == "prepared" {
            publish(&tx, id, attempt, false)?;
            tx.commit()?;
            return Ok(Step::Changed);
        }
        let Some(target) = config
            .target(&name)
            .filter(|t| t.binding == binding && !late)
        else {
            let reason = if late {
                "已错过执行时间超过一天"
            } else {
                "连接或 Agent 配置已变化"
            };
            tx.execute(
                "UPDATE jobs SET state='paused',reason=?,updated=unixepoch() WHERE id=?",
                params![reason, id],
            )?;
            tx.commit()?;
            return Ok(Step::Changed);
        };
        let mut ctx = scoped_context(&tx, task, input, &target.instructions)?;
        if target.resume {
            if let Some(draft) = prior(&tx, task)? {
                ctx["previousDraft"] = draft
            }
        }
        changed(tx.execute("UPDATE jobs SET state='running',attempt=attempt+1,revision=(SELECT revision FROM tasks WHERE id=?),updated=unixepoch() WHERE id=? AND state='queued'",params![task,id])?)?;
        tx.commit()?;
        Ok(Step::Call(Claim {
            id,
            attempt: attempt + 1,
            target,
            context: ctx,
        }))
    }
    pub fn pump(
        &self,
        config: &Config,
        notify: impl Fn(),
        infer: impl Fn(Provider, &Request) -> std::result::Result<String, String>,
    ) -> Result<bool> {
        let call = match self.next_job(config)? {
            Step::Idle => return Ok(false),
            Step::Changed => {
                notify();
                return Ok(true);
            }
            Step::Call(c) => c,
        };
        notify();
        let answer = call.execute(|provider, request| {
            // Pi starts before dispatch. Honor cancellation during startup.
            let valid = self
                .lock()
                .and_then(|db| {
                    Ok(db.query_row(
              "SELECT EXISTS(SELECT 1 FROM jobs WHERE id=? AND attempt=? AND state='running')",
              params![call.id,call.attempt],|r|r.get::<_,bool>(0))?)
                })
                .map_err(|e| e.to_string())?;
            if !valid {
                return Err("任务已取消".into());
            }
            infer(provider, request)
        });
        let (state, reason, result) = match answer {
            Ok(doc) => ("prepared", "", encode(Some(doc))?),
            Err(_) => ("failed", "未取得可用的文字结果，请检查连接和输入", None),
        };
        self.lock()?.execute("UPDATE jobs SET state=?,reason=?,result=?,updated=unixepoch() WHERE id=? AND attempt=? AND state='running'",params![state,reason,result,call.id,call.attempt])?;
        // In a separate transaction the next tick publishes the durable result, including after restart.
        notify();
        Ok(true)
    }
}
// Only the selected task enters a scheduled turn. Other queue instructions
// (including cancelled or future work) do not count as discussion.
fn scoped_context(db: &Connection, task: i64, input: i64, instructions: &str) -> Result<Value> {
    let mut stmt = db.prepare(
        "SELECT c.role,substr(c.body,1,600) FROM comments c
         LEFT JOIN receipts r ON r.id=c.receipt
         WHERE c.task=? AND coalesce(r.undone,0)=0
         AND NOT EXISTS(SELECT 1 FROM jobs WHERE input=c.id)
         ORDER BY c.id DESC LIMIT 6",
    )?;
    let mut comments = stmt
        .query_map([task], |r| {
            Ok(json!({"role":r.get::<_,String>(0)?,"body":r.get::<_,String>(1)?}))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    comments.reverse();
    Ok(db.query_row(
        "SELECT c.body,t.title,t.description,t.status,t.properties,t.checklist,datetime('now','localtime')
         FROM tasks t JOIN comments c ON c.task=t.id WHERE t.id=? AND c.id=?",
        params![task,input],|r|{
            Ok(json!({
                "mode":"worker","scope":task,"instructions":instructions,
                "input":r.get::<_,String>(0)?,"localTime":r.get::<_,String>(6)?,
                "tasks":[{
                    "id":task, "title":r.get::<_,String>(1)?,
                    "description":r.get::<_,String>(2)?, "status":r.get::<_,String>(3)?,
                    "properties":decode::<Properties>(r,4)?,
                    "checklist":decode::<Vec<Check>>(r,5)?,"comments":comments
                }]
            }))
        })?)
}
pub(super) fn prior(db: &Connection, task: i64) -> Result<Option<Value>> {
    Ok(db.query_row("SELECT d.title,substr(d.body,1,8000),length(d.body)>8000 FROM receipts r JOIN docs d ON d.id=r.document WHERE r.task=?1 AND d.task=?1 AND r.undone=0 ORDER BY r.id DESC LIMIT 1",[task],|r|Ok(json!({"title":r.get::<_,String>(0)?,"body":r.get::<_,String>(1)?,"truncated":r.get::<_,bool>(2)?}))).optional()?)
}
impl Claim {
    fn execute(
        &self,
        infer: impl Fn(Provider, &Request) -> std::result::Result<String, String>,
    ) -> std::result::Result<Artifact, String> {
        let start = std::time::Instant::now();
        let request = Request::bounded(
            &self.context,
            crate::context::Budget::model(&self.target.provider),
        )?;
        let raw = crate::pi::run(
            self.context["input"].as_str().unwrap_or_default(),
            true,
            |_| infer(self.target.provider.clone(), &request),
            |_| Err("不可跨事项查阅".into()),
        )?;
        let v: Value = serde_json::from_str(&raw).map_err(|_| "格式错误")?;
        if v["action"] != "none" {
            return Err("仅允许生成资料".into());
        }
        let title = v["title"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("事项整理");
        let body = v["reply"].as_str().unwrap_or_default();
        Ok(Artifact {
            title: validate(title, 180).map_err(|e| e.to_string())?.into(),
            body: validate(body, 64000).map_err(|e| e.to_string())?.into(),
            source: self.target.provider.label(),
            elapsed: start.elapsed().as_millis() as i64,
        })
    }
}
fn publish(tx: &Connection, id: i64, attempt: i64, accept: bool) -> Result<()> {
    let (task,input,name,stale,doc)=tx.query_row("SELECT j.task,j.input,j.agent,j.revision!=t.revision,j.result FROM jobs j JOIN tasks t ON t.id=j.task
 WHERE j.id=? AND j.attempt=? AND j.state='prepared' AND t.archived=0 AND t.status!='done' AND (j.reason!='')=?",params![id,attempt,accept],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,String>(2)?,r.get::<_,bool>(3)?,decode::<Artifact>(r,4)?))).optional()?.ok_or(Error::Conflict)?;
    if occupied(tx, task)? {
        return Err(Error::JobPending);
    }
    if stale && !accept {
        tx.execute("UPDATE jobs SET reason='执行期间事项有更新，请核对结果',updated=unixepoch() WHERE id=?",[id])?;
        return Ok(());
    }
    tx.execute(
        "INSERT INTO docs(task,title,body,kind) VALUES(?,?,?,'文档')",
        params![task, doc.title, doc.body],
    )?;
    let document = tx.last_insert_rowid();
    let author = if name.is_empty() { "UMI" } else { &name };
    tx.execute("INSERT INTO receipts(comment,task,document,source,elapsed,outcome,revision) VALUES(?,?,?,?,?,'生成事项资料',0)",params![input,task,document,format!("{author} · {}",doc.source),doc.elapsed])?;
    tx.execute(
        "INSERT INTO comments(role,task,body,receipt) VALUES('assistant',?,?,?)",
        params![
            task,
            format!("{author} 已整理《{}》。", doc.title),
            tx.last_insert_rowid()
        ],
    )?;
    tx.execute(
        "UPDATE tasks SET revision=revision+1,updated=unixepoch() WHERE id=?",
        [task],
    )?;
    history(tx, task)?;
    changed(tx.execute("UPDATE jobs SET state='succeeded',reason='',result=NULL,document=?,updated=unixepoch() WHERE id=? AND state='prepared'",params![document,id])?)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup(path: &Path) -> (Store, Config) {
        let db = Store::open(path).unwrap();
        db.apply(serde_json::from_value(json!({"kind":"create","title":"总结"})).unwrap())
            .unwrap();
        let config = Config {
            main: Some(Provider::Ollama {
                model: "one".into(),
            }),
            workers: vec![],
        };
        db.job_command(
            Command::Submit {
                task: 1,
                revision: 1,
                body: "整理本次讨论".into(),
                agent: String::new(),
                due: None,
            },
            &config,
        )
        .unwrap();
        (db, config)
    }
    fn idle(db: &Store, config: &Config) -> bool {
        !db.pump(config, || {}, |_, _| panic!("unexpected model call"))
            .unwrap()
    }
    fn state(db: &Store) -> String {
        db.read().unwrap().jobs.remove(0).state
    }
    #[test]
    fn crash_after_result_publishes_exactly_once() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("test.sqlite3");
        let (db, c) = setup(&path);
        drop(db);
        let db = Store::open(&path).unwrap();
        db.recover().unwrap();
        assert!(db
            .claim(Input::Comment { task: 1, id: 1 }, "duplicate")
            .is_err());
        db.pump(
            &c,
            || {},
            |_, req| {
                assert!(req.input.contains("整理本次讨论"));
                assert!(idle(&db, &c));
                Ok(agent::empty_reply())
            },
        )
        .unwrap();
        assert_eq!(state(&db), "prepared");
        drop(db);
        let db = Store::open(&path).unwrap();
        db.recover().unwrap();
        assert!(!idle(&db, &Config::default()));
        assert!(idle(&db, &c));
        let w = db.read().unwrap();
        assert_eq!(w.jobs[0].state, "succeeded");
        assert_eq!(w.docs.len(), 1);
        assert_eq!(w.comments.len(), 2);
        assert_eq!(w.comments[1].run.as_ref().unwrap().input, w.jobs[0].input);
    }
    #[test]
    fn interrupted_requires_retry_and_cancel_fences_late_result() {
        let (db, c) = setup(Path::new(":memory:"));
        assert!(matches!(db.next_job(&c).unwrap(), Step::Call(_)));
        db.recover().unwrap();
        assert!(idle(&db, &c));
        assert_eq!(state(&db), "interrupted");
        db.job_command(Command::Retry { id: 1, attempt: 1 }, &c)
            .unwrap();
        db.pump(
            &c,
            || {},
            |_, _| {
                assert!(db
                    .job_command(Command::Cancel { id: 1, attempt: 1 }, &c)
                    .is_err());
                db.job_command(Command::Cancel { id: 1, attempt: 2 }, &c)
                    .unwrap();
                Ok(agent::empty_reply())
            },
        )
        .unwrap();
        assert_eq!(state(&db), "cancelled");
        assert!(idle(&db, &c));
        assert!(db.read().unwrap().docs.is_empty());
    }
    #[test]
    fn no_early_call_wrong_provider_or_late_delivery() {
        let (db, c) = setup(Path::new(":memory:"));
        db.lock()
            .unwrap()
            .execute("UPDATE jobs SET due=unixepoch()+180", [])
            .unwrap();
        assert!(idle(&db, &c));
        assert_eq!(state(&db), "queued");
        db.lock()
            .unwrap()
            .execute("UPDATE jobs SET due=unixepoch()", [])
            .unwrap();
        let other = Config {
            main: Some(Provider::Ollama {
                model: "second".into(),
            }),
            workers: vec![],
        };
        assert!(!idle(&db, &other));
        assert_eq!(state(&db), "paused");
        db.job_command(Command::Retry { id: 1, attempt: 0 }, &other)
            .unwrap();
        db.lock()
            .unwrap()
            .execute("UPDATE jobs SET due=unixepoch()-86401", [])
            .unwrap();
        assert!(!idle(&db, &other));
        assert!(db.read().unwrap().jobs[0].reason.contains("一天"));
        db.apply(
            serde_json::from_value(
                json!({"kind":"edit","id":1,"revision":2,"title":"总结","status":"done"}),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(state(&db), "cancelled");
    }
    #[test]
    fn updated_task_requires_explicit_acceptance() {
        let (db, c) = setup(Path::new(":memory:"));
        db.pump(
            &c,
            || {},
            |_, _| {
                db.apply(Action::Comment {
                    id: 1,
                    revision: 2,
                    body: "要求变了".into(),
                })
                .unwrap();
                Ok(agent::empty_reply())
            },
        )
        .unwrap();
        assert!(!idle(&db, &c));
        assert!(idle(&db, &c));
        let w = db.read().unwrap();
        assert_eq!(w.jobs[0].preview.as_deref(), Some("收到"));
        assert!(w.docs.is_empty());
        db.job_command(Command::Accept { id: 1, attempt: 1 }, &c)
            .unwrap();
        assert!(db
            .job_command(Command::Accept { id: 1, attempt: 1 }, &c)
            .is_err());
        assert_eq!(db.read().unwrap().docs.len(), 1);
    }
    #[test]
    fn named_agent_sees_only_authorized_discussion() {
        let (db, mut c) = setup(Path::new(":memory:"));
        db.job_command(Command::Cancel { id: 1, attempt: 0 }, &c)
            .unwrap();
        db.apply(Action::Note {
            task: None,
            body: "私聊信息".into(),
        })
        .unwrap();
        db.apply(Action::Comment {
            id: 1,
            revision: 2,
            body: "新评论".into(),
        })
        .unwrap();
        c.workers.push(Worker {
            name: "编辑".into(),
            prompt: "撰写摘要".into(),
            provider: Provider::Ollama {
                model: "worker".into(),
            },
            enabled: true,
            automatic: false,
            resume: false,
        });
        db.job_command(
            Command::Submit {
                task: 1,
                revision: 3,
                body: "制作大纲".into(),
                agent: "编辑".into(),
                due: None,
            },
            &c,
        )
        .unwrap();
        db.pump(
            &c,
            || {},
            |provider, req| {
                assert_eq!(req.phase, crate::harness::Phase::Delegating);
                assert!(provider.label().contains("worker"));
                for text in ["制作大纲", "新评论", "撰写摘要"] {
                    assert!(req.input.contains(text))
                }
                for text in ["私聊信息", "整理本次讨论"] {
                    assert!(!req.input.contains(text))
                }
                Ok(agent::empty_reply())
            },
        )
        .unwrap();
        assert!(!idle(&db, &c));
        assert_eq!(db.read().unwrap().docs.len(), 1);
    }
    #[test]
    fn malformed_results_do_not_run_actions_or_replay() {
        let (db, c) = setup(Path::new(":memory:"));
        db.pump(
            &c,
            || {},
            |_, _| Ok(json!({"action":"create","title":"越权","reply":"xx"}).to_string()),
        )
        .unwrap();
        assert_eq!(state(&db), "failed");
        assert!(idle(&db, &c));
        let w = db.read().unwrap();
        assert_eq!(w.tasks.len(), 1);
        assert!(w.docs.is_empty());
    }
}
