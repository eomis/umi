//! File creation is an external effect. Record it exactly once and report
//! separately when the file exists but SQLite cannot save the receipt.
use super::{current, finish, running, Error, Plan, Result};
use rusqlite::{params, Connection, TransactionBehavior};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize, Default)]
pub enum Language {
    #[default]
    #[serde(rename = "zh-CN")]
    Chinese,
    #[serde(rename = "en")]
    English,
}

pub fn source_exists(db: &Connection, task: i64, source: Option<i64>, body: &str) -> Result<()> {
    if let Some(id) = source {
        let valid: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM comments c JOIN receipts r ON c.receipt=r.id
              JOIN docs d ON d.id=r.document AND d.task=c.task
              WHERE c.task=? AND c.id=? AND c.role='assistant' AND r.undone=0 AND d.body=?)",
            params![task, id, body],
            |r| r.get(0),
        )?;
        if !valid || id <= 0 {
            return Err(Error::Stale);
        }
    }
    Ok(())
}

// Never pass the comment through the ordinary user-input or scheduling path.
fn record(
    db: &mut Connection,
    id: i64,
    body: &str,
    name: &str,
    source: Option<i64>,
    lang: &Language,
) -> Result<i64> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    running(&tx, id)?;
    let (task, revision) = tx.query_row(
        "SELECT task,revision FROM tool_runs WHERE id=? AND kind='create'",
        [id],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
    )?;
    current(&tx, task, revision)?;
    source_exists(&tx, task, source, body)?;
    let mut message = match lang {
        Language::Chinese => format!("已创建 {name} · 执行 #{id}"),
        Language::English => format!("Created {name} · Run #{id}"),
    };
    if let Some(comment) = source {
        message.push_str(&match lang {
            Language::Chinese => format!(" · 来源评论 #{comment}"),
            Language::English => format!(" · Comment #{comment}"),
        });
    }
    // The task revision trigger revokes every pending tool. Finish this run
    // first, in the same transaction as the comment and revision.
    finish(&tx, id, Ok(Some(body)))?;
    tx.execute(
        "UPDATE tool_runs SET target=? WHERE id=?",
        params![name, id],
    )?;
    tx.execute(
        "INSERT INTO comments(task,role,body) VALUES(?,'assistant',?)",
        params![task, message],
    )?;
    let comment = tx.last_insert_rowid();
    if tx.execute(
        "UPDATE tasks SET revision=revision+1,updated=unixepoch() WHERE id=? AND revision=?",
        params![task, revision],
    )? != 1
    {
        return Err(Error::Stale);
    }
    tx.execute("INSERT INTO history(task,revision,title,status) SELECT id,revision,title,status FROM tasks WHERE id=?",[task])?;
    tx.commit()?;
    Ok(comment)
}

pub fn created(db: &mut Connection, id: i64, plan: &Plan) -> Value {
    let super::Action::Create {
        path,
        body,
        source,
        language,
    } = &plan.action
    else {
        unreachable!()
    };
    let name = path.rsplit('/').next().unwrap_or(path);
    let comment = record(db, id, body, name, *source, language).ok();
    if comment.is_none() {
        // Best effort only. Even if the database is full, do not pretend
        // the filesystem write failed or offer to repeat it.
        if db
            .execute(
                "UPDATE tool_runs SET state='succeeded',target=?,reason='receiptMissing',
            updated=unixepoch() WHERE id=? AND state='running'",
                params![name, id],
            )
            .is_err()
        {
            let _ = db.execute(
                "UPDATE tool_runs SET state='interrupted',updated=unixepoch()
                WHERE id=? AND state='running'",
                [id],
            );
        }
    }
    json!({"kind":"create","name":name,"path":plan.target,"run":id,"comment":comment})
}
