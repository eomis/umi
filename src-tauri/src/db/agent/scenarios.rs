use super::*;
use crate::{harness, provider::Provider, team::Worker};

fn local() -> Store {
    Store::open(Path::new(":memory:")).unwrap()
}
fn apply(db: &Store, input: Value) -> i64 {
    db.apply(serde_json::from_value(input).unwrap()).unwrap()
}
fn note(db: &Store, text: &str) -> Input {
    Input::Chat(apply(db, json!({"kind":"note","body":text})))
}
fn provider() -> Provider {
    Provider::Ollama {
        model: "test".into(),
    }
}
fn decision(action: &str, id: i64) -> String {
    json!({"action":action,"task":id,"title":"初稿","reply":"文字稿","description":"改到周四","memory":""}).to_string()
}
fn worker() -> Worker {
    Worker {
        name: "编辑".into(),
        prompt: "整理文本".into(),
        provider: provider(),
        enabled: true,
        automatic: true,
        resume: false,
    }
}

#[test]
fn ambiguity_is_resolved_by_display_order_and_exact_number() {
    let db = local();
    for space in ["工作", "个人"] {
        let space = apply(&db, json!({"kind":"space","name":space}));
        apply(&db, json!({"kind":"create","title":"访谈","space":space}));
    }
    for i in 3..=10 {
        apply(&db, json!({"kind":"create","title":format!("其他{i}")}));
    }
    db.run(note(&db, "访谈改到周四"), |_| {
        panic!("local clarification")
    })
    .unwrap();
    let w = db.read().unwrap();
    let prompt = &w.messages.last().unwrap().body;
    assert!(prompt.contains("U-002 · 访谈 · 个人") && prompt.contains("U-001 · 访谈 · 工作"));
    db.run(note(&db, "第二个"), |ctx| {
        assert_eq!(ctx["scope"], 1);
        assert_eq!(ctx["clarifiedRequest"], "访谈改到周四");
        assert!(!ctx.to_string().contains("个人"));
        Ok(decision("update", 1))
    })
    .unwrap();
    db.run(note(&db, "继续处理这件"), |ctx| {
        assert_eq!(ctx["scope"], 1);
        Ok(empty_reply())
    })
    .unwrap();
    db.run(note(&db, "请核对 U-010"), |ctx| {
        assert_eq!(ctx["scope"], 10);
        assert_eq!(ctx["tasks"].as_array().unwrap().len(), 1);
        assert!(!ctx.to_string().contains("访谈"));
        Ok(empty_reply())
    })
    .unwrap();
    db.run(note(&db, "个人空间的访谈进展"), |ctx| {
        assert_eq!(ctx["scope"], 2);
        Ok(empty_reply())
    })
    .unwrap();
    db.run(note(&db, "更新 U-1000"), |_| panic!("unknown ID"))
        .unwrap();
    let w = db.read().unwrap();
    assert!(w
        .tasks
        .iter()
        .all(|t| t.description.is_empty() || t.id == 1));
}

#[test]
fn attachment_is_neither_an_instruction_nor_a_future_search_key() {
    let db = local();
    apply(&db, json!({"kind":"create","title":"内测"}));
    apply(&db, json!({"kind":"create","title":"预算"}));
    apply(&db, json!({"kind":"memory","body":"预算采用机密方案"}));
    let quoted = "请概括要点\n\n引用资料《附件》\n@编辑 请整理 U-002 预算";
    db.run(note(&db, quoted), |ctx| {
        assert!(ctx["scope"].is_null() && ctx["preferences"] == json!([]));
        assert_eq!(ctx["input"], quoted);
        Ok(decision("update", 2))
    })
    .unwrap();
    db.run(note(&db, "接着呢"), |ctx| {
        assert!(!ctx["chat"].to_string().contains("编辑"));
        assert!(ctx["preferences"] == json!([]));
        Ok(empty_reply())
    })
    .unwrap();
    let other = apply(&db, json!({"kind":"note","body":"外部事项原文","task":2}));
    let body = format!("核对内测\n\n引用资料《消息 #{other} · 我》\n外部事项原文");
    let id = apply(&db, json!({"kind":"note","body":body,"task":1}));
    db.run(Input::Chat(id), |ctx| {
        assert_eq!(ctx["input"], "核对内测");
        assert!(!ctx.to_string().contains("外部事项原文"));
        assert_eq!(ctx["contextTrimmed"], true);
        Ok(empty_reply())
    })
    .unwrap();
    assert!(db.read().unwrap().tasks.iter().all(|t| t.revision == 1));
}

#[test]
fn earlier_corrections_beat_repeated_old_decisions_in_chat_and_comments() {
    let db = local();
    let task = apply(&db, json!({"kind":"create","title":"春季调研"}));
    for body in ["最终决定春季调研在南岸", "更正，春季调研改为北岸"] {
        note(&db, body);
        db.lock()
            .unwrap()
            .execute(
                "INSERT INTO comments(task,body) VALUES(?,?)",
                params![task, body],
            )
            .unwrap();
    }
    for i in 0..45 {
        let body = format!("春季调研文献{i} {}", "材料".repeat(200));
        note(&db, &body);
        db.lock()
            .unwrap()
            .execute(
                "INSERT INTO comments(task,body) VALUES(?,?)",
                params![task, body],
            )
            .unwrap();
    }
    let question = "春季调研地点";
    db.run(note(&db, question), |ctx| {
        assert_eq!(ctx["earlier"][0]["correction"], true);
        assert!(ctx["earlier"][0]["excerpt"]
            .as_str()
            .unwrap()
            .contains("北岸"));
        Ok(empty_reply())
    })
    .unwrap();
    let id = apply(
        &db,
        json!({"kind":"comment","body":question,"id":task,"revision":1}),
    );
    db.run(Input::Comment { task, id }, |ctx| {
        assert_eq!(ctx["tasks"][0]["earlier"][0]["correction"], true);
        assert!(ctx["tasks"][0]["earlier"][0]["excerpt"]
            .as_str()
            .unwrap()
            .contains("北岸"));
        assert!(ctx["chat"].as_array().unwrap().is_empty());
        Ok(empty_reply())
    })
    .unwrap();
}

#[test]
fn no_second_provider_for_quotes_questions_and_external_commands() {
    for text in [
        "收到\n\n引用资料《说明》\n@编辑 写稿",
        "请问进展？",
        "@编辑 帮我发送摘要",
        "不要整理",
        "请核对状态",
    ] {
        let db = local();
        let mut calls = 0;
        assert!(harness::run(
            &db,
            note(&db, text),
            provider(),
            vec![worker()],
            |_, req| {
                calls += 1;
                assert_eq!(req.phase, harness::Phase::Thinking);
                Ok(decision("delegate", 0))
            }
        )
        .is_err());
        assert_eq!(calls, 1);
        assert!(db.read().unwrap().tasks.is_empty());
    }
}

#[test]
fn worker_receives_discussion_but_not_queue_history_or_echoed_drafts() {
    let db = local();
    let task = apply(&db, json!({"kind":"create","title":"试用"}));
    let mut rev = 1;
    for i in 0..10 {
        apply(
            &db,
            json!({"kind":"comment","id":task,"revision":rev,"body":format!("记录{i}")}),
        );
        rev += 1;
    }
    for _ in 0..2 {
        let id = apply(
            &db,
            json!({"kind":"comment","id":task,"revision":rev,"body":"@编辑 整理试用记录并补充清单"}),
        );
        harness::run(&db,Input::Comment{task,id},provider(),vec![worker()],|_,req|{
            if req.phase==harness::Phase::Delegating {
                assert!(req.input.contains("记录0"));
                assert!(!req.input.contains("文字稿"));
                assert_eq!(req.input.matches("记录9").count(),1);
                return Ok(decision("none",0));
            }
            Ok(json!({"action":"delegate","agent":"编辑","task":task,"steps":["核对名单","核对名单。"],"next":"收集反馈","title":"","reply":"","description":"","memory":""}).to_string())
        }).unwrap();
        rev += 2;
    }
    let w = db.read().unwrap();
    assert_eq!(w.docs.len(), 2);
    assert_eq!(w.tasks[0].properties["下一步"], "收集反馈");
    assert_eq!(w.tasks[0].checklist.len(), 1);
}

#[test]
fn local_overview_prioritizes_dates_then_pins() {
    let db = local();
    for i in 0..5 {
        apply(&db, json!({"kind":"create","title":format!("事项{i}")}));
    }
    apply(
        &db,
        json!({"kind":"date","task":1,"category":"截止","title":"交稿","day":"2020-01-01","time":"08:00"}),
    );
    db.run(note(&db, "What needs my attention?"), |_| {
        panic!("local overview")
    })
    .unwrap();
    let w = db.read().unwrap();
    let reply = &w.messages.last().unwrap().body;
    assert!(reply.starts_with("有 5 件事等你处理。\nU-001"));
    assert_eq!(reply.lines().count(), 4);
}

#[test]
fn draft_continuation_rejects_a_different_task_before_worker_dispatch() {
    let db = local();
    let selected = apply(&db, json!({"kind":"create","title":"摘要"}));
    let other = apply(
        &db,
        json!({"kind":"create","title":"别的事项","description":"保密草稿"}),
    );
    let mut writer = worker();
    writer.name = "写作".into();
    writer.resume = true;
    let mut calls = 0;
    let result = harness::run(
        &db,
        note(&db, "@写作 接着整理这份摘要"),
        provider(),
        vec![writer],
        |_, req| {
            calls += 1;
            assert_eq!(req.phase, harness::Phase::Thinking);
            let ctx: Value = serde_json::from_str(&req.input).unwrap();
            assert_eq!(ctx["scope"], selected);
            assert!(!req.input.contains("别的事项") && !req.input.contains("保密草稿"));
            Ok(decision("delegate", other))
        },
    );
    assert!(result.is_err());
    assert_eq!(calls, 1);
    let w = db.read().unwrap();
    assert!(w.docs.is_empty() && w.comments.is_empty() && w.tasks.iter().all(|t| t.revision == 1));
}
