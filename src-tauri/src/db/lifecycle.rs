use super::*;
use crate::{harness, provider::Provider};
use serde_json::json;
fn note(db: &Store) -> Input {
    Input::Chat(
        db.record(
            Action::Note {
                task: None,
                body: "核对先前的说明".into(),
            },
            true,
        )
        .unwrap(),
    )
}
fn decision(action: &str, id: i64) -> String {
    json!({"action":action,"task":id,"title":"计划","description":"已更新","memory":"","reply":"已核对"}).to_string()
}
fn model() -> Provider {
    Provider::Ollama {
        model: "fixture".into(),
    }
}
fn task(db: &Store) -> i64 {
    db.apply(
        serde_json::from_value(
            json!({"kind":"create","title":"复盘","description":"题".repeat(500)+"隐藏结论"}),
        )
        .unwrap(),
    )
    .unwrap()
}
#[test]
fn restart_and_retry_are_idempotent() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("db");
    let db = Store::open(&path).unwrap();
    let input = note(&db);
    let lease = db.claim(input, "fixture").unwrap();
    db.checkpoint(lease, "判断输入").unwrap();
    drop(db);
    let db = Store::open(&path).unwrap();
    assert_eq!(db.recover().unwrap(), 1);
    assert_eq!(db.read().unwrap().pending[0].state, "interrupted");
    assert!(db.run(input, |_| Err("网络不可用".into())).is_err());
    assert_eq!(db.read().unwrap().pending[0].attempt, 2);
    db.run(input, |_| Ok(decision("create", 0))).unwrap();
    assert!(db.run(input, |_| panic!()).is_err());
    let w = db.read().unwrap();
    assert_eq!(w.tasks.len(), 1);
    assert!(w.pending.is_empty());
}
#[test]
fn stop_before_second_call_and_stop_before_commit() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    let id = task(&db);
    let input = note(&db);
    for action in ["inspect", "update"] {
        let mut calls = 0;
        assert!(harness::run(&db, input, model(), vec![], |_, _| {
            calls += 1;
            let w = db.read().unwrap();
            let run = &w.pending[0];
            db.apply(Action::Stop {
                id: run.id,
                attempt: run.attempt,
            })
            .unwrap();
            Ok(decision(action, id))
        })
        .is_err());
        assert_eq!(calls, 1);
        let w = db.read().unwrap();
        assert_eq!(w.tasks[0].revision, 1);
        assert!(w.pending.is_empty());
    }
}
#[test]
fn bounded_inspection_only() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    let id = task(&db);
    let input = note(&db);
    let mut calls = 0;
    assert!(harness::run(&db, input, model(), vec![], |_, _| {
        calls += 1;
        Ok(decision("inspect", 9999))
    })
    .is_err());
    assert_eq!(calls, 1);
    calls = 0;
    harness::run_named(
        &db,
        input,
        model(),
        vec![],
        harness::Profile {
            nickname: Some("小林".into()),
            ..Default::default()
        },
        |_, req| {
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&req.input).unwrap()["userNickname"],
                "小林"
            );
            calls += 1;
            if calls == 1 {
                assert_eq!(req.phase, harness::Phase::Thinking);
                assert!(!req.input.contains("隐藏结论"));
                return Ok(decision("inspect", id));
            }
            assert_eq!(req.phase, harness::Phase::Inspecting);
            assert!(req.input.contains("隐藏结论"));
            Ok(decision("none", id))
        },
    )
    .unwrap();
    assert_eq!(calls, 2);
    let input = note(&db);
    calls = 0;
    assert!(harness::run(&db, input, model(), vec![], |_, _| {
        calls += 1;
        Ok(decision("inspect", id))
    })
    .is_err());
    assert_eq!(calls, 2)
}
#[test]
fn manual_correction_wins_over_inflight_memory() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    let input = note(&db);
    db.run(input,|_|Ok(json!({"action":"none","title":"","task":0,"reply":"收到","description":"","memory":"周三不约"}).to_string())).unwrap();
    let id = db.read().unwrap().memories[0].id;
    let next = note(&db);
    assert!(db
        .run(next, |_| {
            db.apply(Action::Remove {
                entity: "memory".into(),
                id,
            })
            .unwrap();
            Ok(decision("none", 0))
        })
        .is_err());
    db.run(next, |ctx| {
        assert!(ctx["chat"].as_array().unwrap().is_empty());
        Ok(decision("none", 0))
    })
    .unwrap();
    assert!(db.read().unwrap().memories.is_empty())
}
#[test]
fn corrected_memory_blocks_second_call() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    let id = task(&db);
    db.run(note(&db),|_|Ok(json!({"action":"none","title":"","task":0,"reply":"收到","description":"","memory":"周三不约"}).to_string())).unwrap();
    let memory = db.read().unwrap().memories[0].id;
    let mut calls = 0;
    assert!(harness::run(&db, note(&db), model(), vec![], |_, _| {
        calls += 1;
        assert_eq!(db.pending().unwrap()[0].state, "running");
        db.apply(Action::Remove {
            entity: "memory".into(),
            id: memory,
        })
        .unwrap();
        Ok(decision("inspect", id))
    })
    .is_err());
    assert_eq!(calls, 1);
    assert_eq!(db.pending().unwrap()[0].state, "failed");
}
#[test]
fn migrate_existing_reminder_and_reset_only_when_rescheduled() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("legacy.sqlite3");
    let raw = Connection::open(&path).unwrap();
    raw.execute_batch(include_str!("../../migrations/001.sql"))
        .unwrap();
    raw.execute_batch(include_str!("../../migrations/002.sql"))
        .unwrap();
    raw.execute(
        "INSERT INTO dates(title,day,time,kind) VALUES ('讨论','2026-12-27','14:00','提醒')",
        [],
    )
    .unwrap();
    drop(raw);
    let store = Store::open(&path).unwrap();
    let ack = || Action::Acknowledge {
        id: 1,
        day: "2026-12-27".into(),
        time: "14:00".into(),
    };
    assert!(!store.read().unwrap().dates[0].acknowledged);
    store.apply(ack()).unwrap();
    let update = |time: &str| Action::Date {
        id: Some(1),
        title: "讨论".into(),
        day: "2026-12-27".into(),
        time: time.into(),
        category: "提醒".into(),
        task: None,
    };
    store.apply(update("14:00")).unwrap();
    assert!(store.read().unwrap().dates[0].acknowledged);
    store.apply(update("15:00")).unwrap();
    assert!(store.apply(ack()).is_err());
    assert!(!store.read().unwrap().dates[0].acknowledged);
}
#[test]
fn relevant_old_chat_respects_retired_sources() {
    let db = Store::open(std::path::Path::new(":memory:")).unwrap();
    let say = |body: &str| {
        db.apply(Action::Note {
            body: body.into(),
            task: None,
        })
        .unwrap()
    };
    say(&format!("{}白鹭春季试飞选在北岸", "项目背景".repeat(180)));
    let retired = say("白鹭春季试飞选在旧地址");
    db.lock()
        .unwrap()
        .execute("INSERT INTO retired_sources(message) VALUES(?)", [retired])
        .unwrap();
    for i in 0..600 {
        say(&format!("其他输入{i}"));
    }
    let input = Input::Chat(say("白鹭春季试飞选在哪里"));
    db.run(input, |ctx| {
        assert!(ctx["chat"].as_array().unwrap().len() > 6);
        assert!(ctx["contextTrimmed"] == true);
        assert!(ctx["earlier"].to_string().contains("北岸"));
        assert!(!ctx.to_string().contains("旧地址"));
        Ok(agent::empty_reply())
    })
    .unwrap();
}
