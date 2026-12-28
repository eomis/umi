use super::*;
use serde_json::json;
fn save(db: &Store, id: Option<i64>, body: &str, usage: &str) -> Result<i64> {
    db.apply(Action::Memory {
        category: None,
        id,
        body: body.to_owned(),
        usage: Some(usage.to_owned()),
    })
}
fn check(db: &Store, text: &str, expected: &[&str]) {
    let id = db
        .apply(Action::Note {
            body: text.into(),
            task: None,
        })
        .unwrap();
    db.run(Input::Chat(id), |ctx| {
        assert_eq!(ctx["preferences"], json!(expected));
        Ok(agent::empty_reply())
    })
    .unwrap()
}
#[test]
fn old_preferences_survive_migration_and_compete_by_relevance() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v3");
    let db = Connection::open(&path).unwrap();
    for migration in [
        include_str!("../../../migrations/001.sql"),
        include_str!("../../../migrations/002.sql"),
        include_str!("../../../migrations/003.sql"),
    ] {
        db.execute_batch(migration).unwrap();
    }
    db.execute("INSERT INTO memories(body) VALUES('周三不排会')", [])
        .unwrap();
    drop(db);
    let db = Store::open(&path).unwrap();
    for i in 0..40 {
        save(&db, None, &format!("访谈记录{i}"), "relevant").unwrap();
    }
    save(&db, None, "用中文回答", "always").unwrap();
    check(&db, "安排周三下午", &["用中文回答", "周三不排会"]);
    check(&db, "准备采购清单", &["用中文回答"]);
    save(&db, Some(1), "周三不排会", "paused").unwrap();
    check(&db, "周三下午", &["用中文回答"]);
    save(&db, Some(1), "周五不排会", "relevant").unwrap();
    check(&db, "周三下午", &["用中文回答"]);
    check(&db, "周五下午", &["用中文回答", "周五不排会"]);
    db.apply(Action::Remove {
        entity: "memory".into(),
        id: 1,
    })
    .unwrap();
    drop(db);
    let db = Store::open(&path).unwrap();
    check(&db, "周五下午", &["用中文回答"]);
}
#[test]
fn profile_limit_is_transactional_and_search_handles_punctuation() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    for text in ["A", "B", "C"] {
        save(&db, None, text, "always").unwrap();
    }
    assert!(matches!(
        save(&db, None, "D", "always"),
        Err(Error::ProfileLimit)
    ));
    save(&db, None, "Use Rust", "relevant").unwrap();
    check(&db, "(RUST) OR ** \"", &["C", "B", "A", "Use Rust"]);
    assert_eq!(db.read().unwrap().memories.len(), 4);
}
#[test]
fn generated_preference_has_source_and_can_be_paused() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    let id = db
        .apply(Action::Note {
            body: "我习惯周三不排会".into(),
            task: None,
        })
        .unwrap();
    db.run(Input::Chat(id),|_|Ok(json!({"action":"none","task":0,"reply":"收到","title":"","description":"","memory":"周三不排会"}).to_string())).unwrap();
    check(&db, "周三下午", &["周三不排会"]);
    let item = db.read().unwrap().memories.remove(0);
    save(&db, Some(item.id), &item.body, "paused").unwrap();
    assert_eq!(db.read().unwrap().memories[0].message, Some(id));
    check(&db, "周三安排", &[]);
}

fn chat(db: &Store, text: &str) -> Input {
    Input::Chat(
        db.apply(Action::Note {
            task: None,
            body: text.into(),
        })
        .unwrap(),
    )
}
fn proposal(body: &str, category: &str, target: i64) -> String {
    json!({"action":"none","task":0,"description":"","title":"","reply":"收到",
        "memory":body,"memoryCategory":category,"memoryTarget":target})
    .to_string()
}
#[test]
fn corrected_convention_keeps_identity_but_replaces_index_and_source() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profile");
    let db = Store::open(&path).unwrap();
    save(&db, None, "使用中文", "always").unwrap();
    db.run(chat(&db, "发布前先预览"), |ctx| {
        assert_eq!(ctx["conventions"], json!([]));
        Ok(proposal("发布前先预览", "memory", 0))
    })
    .unwrap();
    let row = db.read().unwrap().memories.remove(0);
    let input = chat(&db, "发布流程改为先测试");
    db.run(input, |ctx| {
        assert_eq!(ctx["preferences"], json!(["使用中文"]));
        assert_eq!(ctx["conventions"], json!(["发布前先预览"]));
        assert_eq!(
            ctx["editableMemory"],
            json!([{"id":row.id,"list":"conventions","index":0}])
        );
        Ok(proposal("发布前先测试", "memory", row.id))
    })
    .unwrap();
    drop(db);
    let db = Store::open(&path).unwrap();
    let w = db.read().unwrap();
    assert_eq!(w.memories.len(), 2);
    assert_eq!(w.memories[0].id, row.id);
    assert_eq!(w.memories[0].category, "memory");
    assert_ne!(w.memories[0].message, row.message);
    assert!(w.retired.contains(&row.message.unwrap()));
    for (q, expected) in [("预览", json!([])), ("测试", json!(["发布前先测试"]))] {
        db.run(chat(&db, q), |ctx| {
            assert!(!ctx["chat"].to_string().contains("发布前先预览"));
            assert_eq!(ctx["conventions"], expected);
            Ok(agent::empty_reply())
        })
        .unwrap()
    }
}
#[test]
fn invalid_corrections_never_become_new_memories() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    db.run(chat(&db, "周三晚上不排会"), |_| {
        Ok(proposal("周三晚上不排会", "user", 0))
    })
    .unwrap();
    let id = db.read().unwrap().memories[0].id;
    for (text, cat, target) in [
        ("周三改为周四", "user", 99),
        ("周三改为周四", "memory", id),
        ("这次周三改为周四", "user", id),
        ("周三改为周四", "user", 0),
        ("周三安排", "user", id),
        ("周三改为周四", "invalid", id),
        ("我的偏好改为用英文", "user", id),
        ("密码改为周三", "user", id),
    ] {
        db.run(chat(&db, text), |_| Ok(proposal("周四不排会", cat, target)))
            .unwrap();
    }
    let w = db.read().unwrap();
    assert_eq!(w.memories.len(), 1);
    assert_eq!(w.memories[0].body, "周三晚上不排会");
    for mode in ["paused", "always", "relevant"] {
        let body = if mode == "relevant" {
            "周三休息"
        } else {
            "周三晚上不排会"
        };
        save(&db, Some(id), body, mode).unwrap();
        db.run(chat(&db, "周三改为周四"), |ctx| {
            assert_eq!(ctx["editableMemory"], json!([]));
            Ok(proposal("周四不排会", "user", id))
        })
        .unwrap();
        assert_eq!(db.read().unwrap().memories[0].body, body);
    }
}
#[test]
fn receipt_failure_rolls_back_the_task_memory_and_index_together() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    let input = chat(&db, "新建事项安排评审，我通常周三休息");
    db.lock().unwrap().execute_batch("CREATE TRIGGER abort_receipt BEFORE INSERT ON receipts BEGIN SELECT RAISE(ABORT,'fixture'); END;").unwrap();
    let run = || {
        db.run(input, |_|Ok(json!({"action":"create","title":"安排评审","task":0,"description":"","reply":"","memory":"周三休息","memoryCategory":"user","memoryTarget":0}).to_string()))
    };
    assert!(run().is_err());
    let w = db.read().unwrap();
    assert!(w.tasks.is_empty() && w.memories.is_empty());
    assert_eq!(
        db.lock()
            .unwrap()
            .query_row("SELECT count(*) FROM memory_terms", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    db.lock()
        .unwrap()
        .execute_batch("DROP TRIGGER abort_receipt")
        .unwrap();
    run().unwrap();
    assert_eq!(db.read().unwrap().tasks.len(), 1);
    check(&db, "周三", &["周三休息"]);
}

#[test]
fn tied_matches_require_a_more_specific_correction() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    for text in ["周三晚上不排会", "周三上午看周报"] {
        db.run(chat(&db, text), |_| Ok(proposal(text, "user", 0)))
            .unwrap();
    }
    let id = db.read().unwrap().memories[1].id;
    let correct = |text| {
        db.run(chat(&db, text), |_| {
            Ok(proposal("周四晚上不排会", "user", id))
        })
        .unwrap()
    };
    correct("周三改为周四");
    assert_eq!(db.read().unwrap().memories[1].body, "周三晚上不排会");
    correct("周三晚上不排会改为周四晚上");
    assert_eq!(db.read().unwrap().memories[1].body, "周四晚上不排会");
}

#[test]
fn listing_conventions_does_not_lose_them_behind_recent_preferences() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    db.run(chat(&db, "发布前先预览"), |_| {
        Ok(proposal("发布前先预览", "memory", 0))
    })
    .unwrap();
    for i in 0..7 {
        save(&db, None, &format!("偏好{i}"), "relevant").unwrap();
    }
    db.run(chat(&db, "我的协作约定有哪些？"), |ctx| {
        assert_eq!(ctx["conventions"], json!(["发布前先预览"]));
        assert_eq!(ctx["preferences"], json!([]));
        Ok(agent::empty_reply())
    })
    .unwrap();
}

fn observe(db: &Store, days: i64, text: &str) -> i64 {
    let input = chat(db, text);
    let Input::Chat(id) = input else {
        unreachable!()
    };
    db.lock().unwrap().execute("UPDATE messages SET created=unixepoch('now','localtime','start of day','+10 hours',?,'utc') WHERE id=?",params![format!("-{days} days"),id]).unwrap();
    db.run(input, |ctx| {
        assert!(ctx.get("patterns").is_none());
        let mut reply: serde_json::Value =
            serde_json::from_str(&proposal("先给结论", "memory", 0)).unwrap();
        reply["memoryBasis"] = json!("observed");
        Ok(reply.to_string())
    })
    .unwrap();
    id
}
#[test]
fn three_distinct_days_across_restarts_promote_and_forget_all_sources() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("local");
    let db = Store::open(&path).unwrap();
    let a = observe(&db, 8, "周报先给结论再展开");
    observe(&db, 8, "请先给结论");
    assert_eq!(db.read().unwrap().patterns[0].evidence, vec![a]);
    let b = observe(&db, 5, "周报把结论放在开头");
    drop(db);
    let db = Store::open(&path).unwrap();
    db.run(chat(&db, "结论"), |ctx| {
        assert_eq!(ctx["conventions"], json!([]));
        Ok(agent::empty_reply())
    })
    .unwrap();
    assert!(db.read().unwrap().memories.is_empty());
    let c = observe(&db, 0, "开头先给结论，再列风险");
    let w = db.read().unwrap();
    assert!(w.patterns.is_empty());
    assert_eq!(w.memories.len(), 1);
    assert_eq!(w.memories[0].evidence, vec![a, b, c]);
    db.run(chat(&db, "结论"), |ctx| {
        assert_eq!(ctx["conventions"], json!(["先给结论"]));
        Ok(agent::empty_reply())
    })
    .unwrap();
    db.run(chat(&db, "整理周报"), |ctx| {
        assert_eq!(ctx["conventions"], json!(["先给结论"]));
        Ok(agent::empty_reply())
    })
    .unwrap();
    db.run(chat(&db, "风险"), |ctx| {
        assert_eq!(ctx["conventions"], json!([]));
        Ok(agent::empty_reply())
    })
    .unwrap();
    db.apply(Action::Remove {
        entity: "memory".into(),
        id: w.memories[0].id,
    })
    .unwrap();
    let w = db.read().unwrap();
    assert!([a, b, c].iter().all(|v| w.retired.contains(v)));
    assert!(w.patterns.is_empty() && w.memories.is_empty());
}
#[test]
fn provisional_exclusions_expiry_and_dismissal() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    observe(&db, 95, "先给结论");
    observe(&db, 9, "这次先给结论");
    observe(&db, 8, "明天先给结论");
    observe(&db, 7, "请问天气如何");
    observe(&db, 6, "密码的结论");
    assert!(db.read().unwrap().patterns.is_empty());
    let a = observe(&db, 5, "先给结论");
    let b = observe(&db, 1, "先给结论再展开");
    db.apply(Action::DismissPattern { id: a }).unwrap();
    let w = db.read().unwrap();
    assert!(w.patterns.is_empty() && w.retired.contains(&a) && w.retired.contains(&b));
    observe(&db, 0, "先给结论");
    assert_eq!(db.read().unwrap().patterns[0].evidence.len(), 1);
}
#[test]
fn disabling_learning_invalidates_inflight_and_survives_relaunch() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("switch");
    let db = Store::open(&path).unwrap();
    assert!(db
        .run(chat(&db, "我习惯先给结论"), |ctx| {
            assert_eq!(ctx["learning"], true);
            db.apply(Action::Learning { enabled: false }).unwrap();
            Ok(proposal("先给结论", "memory", 0))
        })
        .is_err());
    drop(db);
    let db = Store::open(&path).unwrap();
    observe(&db, 0, "先给结论");
    db.run(chat(&db, "我习惯先给结论"), |ctx| {
        assert_eq!(ctx["learning"], false);
        Ok(proposal("先给结论", "memory", 0))
    })
    .unwrap();
    let w = db.read().unwrap();
    assert!(!w.learning && w.patterns.is_empty() && w.memories.is_empty());
    save(&db, None, "手写内容", "always").unwrap();
    check(&db, "你好", &["手写内容"]);
}
#[test]
fn failed_promotion_can_retry_without_counting_twice() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    observe(&db, 5, "先给结论");
    observe(&db, 4, "先给结论");
    db.lock().unwrap().execute_batch("CREATE TRIGGER abort_promotion BEFORE INSERT ON receipts BEGIN SELECT RAISE(ABORT,'fixture'); END;").unwrap();
    let input = chat(&db, "先给结论再展开");
    let run = || {
        db.run(input,|_|Ok(json!({"action":"none","task":0,"title":"","description":"","reply":"收到","memory":"先给结论","memoryTarget":0,"memoryCategory":"memory","memoryBasis":"observed"}).to_string()))
    };
    assert!(run().is_err());
    let w = db.read().unwrap();
    assert!(w.memories.is_empty());
    assert_eq!(w.patterns[0].evidence.len(), 2);
    db.lock()
        .unwrap()
        .execute_batch("DROP TRIGGER abort_promotion")
        .unwrap();
    run().unwrap();
    assert_eq!(db.read().unwrap().memories[0].evidence.len(), 3);
}

#[test]
fn explicit_rejection_clears_pending_but_not_on_an_exception() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    observe(&db, 6, "先给结论");
    observe(&db, 4, "先给结论再展开");
    db.run(chat(&db, "这次不用先给结论"), |_| {
        Ok(agent::empty_reply())
    })
    .unwrap();
    assert_eq!(db.read().unwrap().patterns[0].evidence.len(), 2);
    db.run(chat(&db, "以后不用先给结论"), |_| {
        Ok(agent::empty_reply())
    })
    .unwrap();
    assert!(db.read().unwrap().patterns.is_empty());
    observe(&db, 0, "先给结论");
    assert!(db.read().unwrap().memories.is_empty());
}

#[test]
fn automatic_conflicts_require_an_explicit_unique_correction() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    db.run(chat(&db, "习惯周三不排会"), |_| {
        Ok(proposal("周三不排会", "user", 0))
    })
    .unwrap();
    let id = db.read().unwrap().memories[0].id;
    for body in ["周三排会", "周三不排会。"] {
        db.run(chat(&db, body), |_| Ok(proposal(body, "user", 0)))
            .unwrap();
    }
    assert_eq!(db.read().unwrap().memories.len(), 1);
    db.run(chat(&db, "周三不排会改为周三排会"), |_| {
        Ok(proposal("周三排会", "user", id))
    })
    .unwrap();
    assert_eq!(db.read().unwrap().memories[0].body, "周三排会");
    db.apply(Action::Remove {
        entity: "memory".into(),
        id,
    })
    .unwrap();
    db.run(chat(&db, "最近如何"), |ctx| {
        assert!(!ctx.to_string().contains("周三"));
        Ok(proposal("周三排会", "user", 0))
    })
    .unwrap();
    db.run(chat(&db, "周三安排"), |_| {
        Ok(proposal("周三排会", "user", 0))
    })
    .unwrap();
    assert!(db.read().unwrap().memories.is_empty());
}

#[test]
fn expired_and_same_day_observations_stay_out_of_history_after_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("db");
    let db = Store::open(&path).unwrap();
    let a = observe(&db, 8, "先给结论再说");
    let b = observe(&db, 8, "先给结论再说");
    db.lock()
        .unwrap()
        .execute(
            "UPDATE observations SET day=date('now','localtime','-90 days')",
            [],
        )
        .unwrap();
    assert!(db.read().unwrap().retired.contains(&a));
    drop(db);
    let db = Store::open(&path).unwrap();
    let w = db.read().unwrap();
    assert!(w.patterns.is_empty() && w.retired.contains(&a) && w.retired.contains(&b));
    db.run(chat(&db, "先给结论"), |ctx| {
        assert!(!ctx.to_string().contains("先给结论再说"));
        Ok(agent::empty_reply())
    })
    .unwrap();
}

#[test]
fn explicit_learning_needs_current_unquoted_evidence_and_no_expiry() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    for body in [
        "请看\n\n引用资料《文档》\n以后先给结论",
        "> 以后先给结论\n收到",
        "本月先给结论",
        "先给结论，有效期三天",
    ] {
        db.run(chat(&db, body), |_| {
            Ok(
                json!({"action":"none","task":0,"title":"","description":"","reply":"收到",
            "memory":"先给结论","memoryCategory":"memory","memoryBasis":"explicit"})
                .to_string(),
            )
        })
        .unwrap();
    }
    assert!(db.read().unwrap().memories.is_empty());
}
