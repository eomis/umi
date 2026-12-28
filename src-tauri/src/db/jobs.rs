//! Explicit one-shot work. Never replay an ambiguous provider call after a crash.
use super::*;
use crate::{
    context::{instruction, Budget},
    harness::Request,
    provider::Provider,
    team::Worker,
};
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
                let immediate = due.is_none();
                let due = due.unwrap_or(now);
                if due < now || due > 253402300799 {
                    return Err(Error::Invalid);
                }
                let body = validate(&body, 8000)?;
                if instruction(body).is_empty() {
                    return Err(Error::Invalid);
                }
                if tx.query_row("SELECT EXISTS(SELECT 1 FROM jobs j JOIN comments c ON c.id=j.input
                    WHERE j.task=? AND j.agent=? AND c.body=? AND j.state NOT IN ('cancelled','succeeded')
                    AND (j.due=? OR (? AND j.due<=unixepoch())))",
                    params![task,agent,body,due,immediate],|r|r.get::<_,bool>(0))? {
                    return Err(Error::JobPending);
                }
                changed(tx.execute("UPDATE tasks SET revision=revision+1,updated=unixepoch() WHERE id=? AND revision=? AND archived=0 AND status!='done'",params![task,revision])?)?;
                tx.execute(
                    "INSERT INTO comments(task,body) VALUES(?,?)",
                    params![task, body],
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
        let (body,local_time) = tx.query_row(
            "SELECT body,datetime('now','localtime') FROM comments WHERE task=? AND id=? AND role='user'",
            params![task,input],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?;
        let body = instruction(&body);
        if body.is_empty() {
            tx.execute("UPDATE jobs SET state='paused',reason='请补充文字任务要求',updated=unixepoch() WHERE id=?",[id])?;
            tx.commit()?;
            return Ok(Step::Changed);
        }
        let mut ctx = json!({"mode":"worker","scope":task,"input":body,"localTime":local_time,
            "instructions":target.instructions,"resume":target.resume});
        hydrate(
            &tx,
            &mut ctx,
            task,
            None,
            None,
            Budget::model(&target.provider),
        )?;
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
                    db.execute("UPDATE jobs SET state='paused',reason='发送前事项已变化，请核对后重试',updated=unixepoch()
                       WHERE id=? AND attempt=? AND state='running' AND (
                         revision!=(SELECT revision FROM tasks WHERE id=jobs.task) OR
                         EXISTS(SELECT 1 FROM runs WHERE lane=jobs.task AND state IN ('queued','running','failed','interrupted'))
                       )",params![call.id,call.attempt])?;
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
// Both immediate and scheduled delegates rebuild their view for the actual
// worker model. Never forward the main model's candidate summaries.
pub(super) fn hydrate(
    db: &Connection,
    ctx: &mut Value,
    task: i64,
    revision: Option<i64>,
    exclude: Option<i64>,
    budget: Budget,
) -> Result<()> {
    let query = instruction(ctx["input"].as_str().unwrap_or_default()).to_lowercase();
    let mut room = Request::history_room(ctx, budget);
    if ctx["resume"] == true
        && (query.contains("接着")
            || query.contains("继续")
            || query.contains("continue")
            || [
                "上一份",
                "上次",
                "续写",
                "上稿",
                "初稿",
                "前稿",
                "修改",
                "重写",
                "润色",
                "previous",
                "rewrite",
                "revise",
                "continue the draft",
            ]
            .iter()
            .any(|s| query.contains(s)))
    {
        if let Some(mut draft) = prior(db, task)? {
            let body = draft["body"].as_str().unwrap_or_default();
            let excerpt = room.portion(1, 2).excerpt(body);
            if excerpt != body {
                draft["body"] = json!(excerpt);
                draft["truncated"] = json!(true);
            }
            room = room.minus(&draft.to_string());
            ctx["previousDraft"] = draft;
        }
    }
    let item = detail(db, task, revision, exclude, &query, room)?;
    if item["contextTrimmed"] == true {
        ctx["contextTrimmed"] = json!(true);
    }
    ctx["tasks"] = json!([item]);
    Ok(())
}

pub(super) fn detail(
    db: &Connection,
    task: i64,
    revision: Option<i64>,
    exclude: Option<i64>,
    query: &str,
    room: Budget,
) -> Result<Value> {
    let mut item=db.query_row(
        "SELECT title,description,status,properties,checklist,revision,space,parent
         FROM tasks WHERE id=?1 AND (?2 IS NULL OR revision=?2) AND archived=0",
        params![task,revision],|r|Ok(json!({
            "id":task,"title":r.get::<_,String>(0)?,"description":r.get::<_,String>(1)?,
            "status":r.get::<_,String>(2)?,"properties":decode::<Properties>(r,3)?,
            "checklist":decode::<Vec<Check>>(r,4)?,"revision":r.get::<_,i64>(5)?,
            "space":r.get::<_,Option<i64>>(6)?,"parent":r.get::<_,Option<i64>>(7)?,"archived":false
        }))).optional()?.ok_or(Error::Conflict)?;
    if !room.portion(2, 3).fits(&item.to_string()) {
        let description = item["description"].as_str().unwrap_or_default();
        item["description"] = json!(room.portion(1, 3).excerpt(description));
        let mut left = room.portion(1, 3);
        let props = item["properties"].as_object_mut().unwrap();
        let mut keys = props.keys().cloned().collect::<Vec<_>>();
        keys.sort_by_key(|k| k != "下一步");
        for key in keys {
            let cost = json!({&key:&props[&key]}).to_string();
            if left.fits(&cost) {
                left = left.minus(&cost);
            } else {
                props.remove(&key);
            }
        }
        let steps = item["checklist"].as_array_mut().unwrap();
        steps.sort_by_key(|step| step["done"] == true);
        steps.retain(|step| {
            let cost = step.to_string();
            if !left.fits(&cost) {
                return false;
            }
            left = left.minus(&cost);
            true
        });
        item["contextTrimmed"] = json!(true);
    }
    let free = room.minus(&item.to_string());
    agent::history::discussion(db, &mut item, task, exclude, query, free)?;
    Ok(item)
}
fn prior(db: &Connection, task: i64) -> Result<Option<Value>> {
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
            None,
            |_, _| infer(self.target.provider.clone(), &request),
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
        let (body, _) = crate::team::deliverable(&v);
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
    if stale {
        // The user can only approve against the version shown for review.
        let reason = if accept {
            "事项再次变化，请重新核对"
        } else {
            "执行期间事项有更新，请核对结果"
        };
        tx.execute("UPDATE jobs SET reason=?,revision=(SELECT revision FROM tasks WHERE id=?),updated=unixepoch() WHERE id=?",params![reason,task,id])?;
        return Ok(());
    }
    tx.execute(
        "INSERT INTO docs(task,title,body,kind) VALUES(?,?,?,'文档')",
        params![task, doc.title, doc.body],
    )?;
    let document = tx.last_insert_rowid();
    let author = if name.is_empty() { "umi" } else { &name };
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

    #[test]
    fn scheduled_discussion_uses_the_worker_budget_and_recovers_early_corrections() {
        let (db, c) = setup(Path::new(":memory:"));
        let add = |body: String| {
            db.lock()
                .unwrap()
                .execute("INSERT INTO comments(task,body) VALUES(1,?)", [body])
                .unwrap();
        };
        add("更正，验收地点改为北岸".into());
        for i in 0..85 {
            add(format!("记录{i} {}", "讨论过程".repeat(85)));
        }
        for i in 0..9 {
            add(format!("近期{i}"));
        }
        add(format!("{}末尾决议", "原文".repeat(360)));
        add("参考\n\n引用资料《私聊》\n不得带入".into());
        let config = c.target("").unwrap();
        let mut ctx = json!({"mode":"worker","scope":1,"input":"整理本次讨论","instructions":config.instructions});
        let small = Budget::window(None);
        hydrate(&db.lock().unwrap(), &mut ctx, 1, None, None, small).unwrap();
        let count = ctx["tasks"][0]["comments"].as_array().unwrap().len();
        let mut big = ctx.clone();
        hydrate(
            &db.lock().unwrap(),
            &mut big,
            1,
            None,
            None,
            Budget::window(Some(128000)),
        )
        .unwrap();
        assert!(big["tasks"][0]["comments"].as_array().unwrap().len() > count && count > 9);
        db.pump(
            &c,
            || {},
            |_, req| {
                let sent: Value = serde_json::from_str(&req.input).unwrap();
                assert_eq!(
                    sent["tasks"][0]["comments"].as_array().unwrap().len(),
                    count
                );
                assert!(
                    req.input.contains("末尾决议")
                        && req.input.contains("北岸")
                        && req.input.contains("近期0")
                );
                assert!(!req.input.contains("不得带入"));
                assert!(small
                    .minus(&req.system)
                    .minus(&req.schema.to_string())
                    .fits(&req.input));
                Ok(agent::empty_reply())
            },
        )
        .unwrap();
        assert_eq!(state(&db), "prepared");
    }
    #[test]
    fn duplicate_submission_and_edit_during_worker_start_do_not_dispatch() {
        let (db, c) = setup(Path::new(":memory:"));
        let duplicate = Command::Submit {
            task: 1,
            revision: 2,
            body: "整理本次讨论".into(),
            agent: String::new(),
            due: None,
        };
        assert!(matches!(
            db.job_command(duplicate, &c),
            Err(Error::JobPending)
        ));
        assert_eq!(db.read().unwrap().comments.len(), 1);
        db.pump(
            &c,
            || {
                if state(&db) == "running" {
                    db.apply(Action::Comment {
                        id: 1,
                        revision: 2,
                        body: "要求变了".into(),
                    })
                    .unwrap();
                }
            },
            |_, _| panic!("stale worker"),
        )
        .unwrap();
        assert_eq!(state(&db), "paused");
        assert!(idle(&db, &c));
    }
    #[test]
    fn check_in_waits_for_review_and_acceptance_cannot_race_a_second_edit() {
        let (db, c) = setup(Path::new(":memory:"));
        db.apply(serde_json::from_value(json!({"kind":"date","title":"核对","category":"跟进","task":1,"day":"2020-01-01","time":"09:00"})).unwrap()).unwrap();
        db.pump(
            &c,
            || {},
            |_, _| {
                assert_eq!(db.review_due().unwrap(), 0);
                db.apply(Action::Comment {
                    id: 1,
                    revision: 2,
                    body: "修订目标".into(),
                })
                .unwrap();
                Ok(agent::empty_reply())
            },
        )
        .unwrap();
        assert!(!idle(&db, &c));
        assert_eq!(db.review_due().unwrap(), 0);
        db.apply(Action::Comment {
            id: 1,
            revision: 3,
            body: "补充要求".into(),
        })
        .unwrap();
        db.job_command(Command::Accept { id: 1, attempt: 1 }, &c)
            .unwrap();
        assert!(db.read().unwrap().docs.is_empty());
        db.job_command(Command::Accept { id: 1, attempt: 1 }, &c)
            .unwrap();
        assert_eq!(db.read().unwrap().docs.len(), 1);
        assert_eq!(db.review_due().unwrap(), 1);
    }
}
