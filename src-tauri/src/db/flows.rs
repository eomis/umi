use super::*;
use serde_json::{json, Value};

fn local() -> Store {
    Store::open(Path::new(":memory:")).unwrap()
}
fn apply(db: &Store, value: Value) -> i64 {
    db.apply(serde_json::from_value(value).unwrap()).unwrap()
}
fn send(db: &Store, body: &str) -> Input {
    Input::Chat(apply(db, json!({"kind":"note","body":body})))
}
fn plan(action: &str, task: i64) -> String {
    json!({"action":action,"task":task,"title":"安排内测","reply":"回复","description":"周一提供名单","memory":""}).to_string()
}
fn task(db: &Store, title: &str) -> i64 {
    apply(db, json!({"kind":"create","title":title}))
}

#[test]
fn upgrades_v1_and_roundtrips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db");
    let old = Connection::open(&path).unwrap();
    old.execute_batch(include_str!("../../migrations/001.sql"))
        .unwrap();
    old.execute_batch("INSERT INTO tasks(title,status) VALUES('旧事项','active');INSERT INTO comments(task,body) VALUES(1,'保留');").unwrap();
    drop(old);
    let db = Store::open(&path).unwrap();
    let space = apply(&db, json!({"kind":"space","name":"研发"}));
    apply(
        &db,
        json!({"kind":"edit","id":1,"revision":1,"title":"旧事项","status":"active","space":space,"description":"补充","pinned":true,"properties":{"完成条件":"评审通过"},"checklist":[{"text":"准备","done":true}]}),
    );
    apply(
        &db,
        json!({"kind":"create","title":"子项","space":space,"parent":1}),
    );
    apply(
        &db,
        json!({"kind":"date","task":1,"category":"日程","title":"评审","day":"2028-02-29","time":"10:00"}),
    );
    apply(
        &db,
        json!({"kind":"document","task":1,"category":"文档","title":"记录","body":"决议"}),
    );
    drop(db);
    let db = Store::open(&path).unwrap();
    let w = db.read().unwrap();
    assert_eq!(w.comments[0].role, "user");
    assert_eq!(w.tasks[0].parent, Some(1));
    assert!(w.tasks[1].pinned);
    assert!(w.tasks[1].checklist[0].done);
    assert_eq!(w.tasks[1].properties["完成条件"], "评审通过");
    assert_eq!(w.docs[0].task, Some(1));
    assert_eq!(w.dates[0].title, "评审");
    assert!(db.apply(serde_json::from_value(json!({"kind":"date","task":1,"category":"日程","title":"评审","day":"2027-02-29","time":"10:00"})).unwrap()).is_err());
}
#[test]
fn receipt_and_source_preserved() {
    let db = local();
    let input = send(&db, "帮我跟进内测");
    db.run(input, |_| Ok(plan("create", 0))).unwrap();
    let w = db.read().unwrap();
    let m = &w.messages[1];
    assert_eq!(m.task, Some(w.tasks[0].id));
    assert_eq!(w.tasks[0].source, Some(w.messages[0].id));
    let id = m.receipt.unwrap();
    db.apply(Action::Undo { id }).unwrap();
    let w = db.read().unwrap();
    assert!(w.tasks[0].archived);
    assert!(w.messages[1].undone);
    assert_eq!(w.messages[0].body, "帮我跟进内测");
    assert!(db.apply(Action::Undo { id }).is_err())
}
#[test]
fn ambiguous_duplicate_and_malformed_do_not_write() {
    let db = local();
    let id = task(&db, "安排 内测");
    for text in ["也许再建一件", "不要建", "安排内测"] {
        db.run(send(&db, text), |_| Ok(plan("create", 0))).unwrap();
    }
    let input = send(&db, "新事项");
    assert!(db.run(input, |_| Ok("not json".into())).is_err());
    assert!(db.run(input, |_| Ok(plan("execute", id))).is_err());
    db.run(input, |_| Ok(plan("update", 999))).unwrap();
    let w = db.read().unwrap();
    assert_eq!(w.tasks.len(), 1);
    assert_eq!(w.tasks[0].revision, 1);
}
#[test]
fn comment_is_scoped_and_undo_restores_description() {
    let db = local();
    let first = task(&db, "第一项");
    task(&db, "私密");
    send(&db, "私密");
    let c = apply(
        &db,
        json!({"kind":"comment","id":first,"body":"确认周一提供名单","revision":1}),
    );
    let input = Input::Comment { task: first, id: c };
    db.run(input, |context| {
        assert!(!context.to_string().contains("私密"));
        assert_eq!(context["tasks"][0]["id"], first);
        Ok(plan("update", first))
    })
    .unwrap();
    let w = db.read().unwrap();
    assert_eq!(w.comments.len(), 2);
    assert_eq!(w.comments[1].role, "assistant");
    let id = w.comments[1].receipt.unwrap();
    assert_eq!(w.comments[1].run.as_ref().unwrap().input, c);
    assert!(db.run(input, |_| panic!()).is_err());
    db.apply(Action::Undo { id }).unwrap();
    let w = db.read().unwrap();
    assert!(w.tasks.iter().all(|t| t.description.is_empty()));
    assert!(w.comments[1].undone);
}
#[test]
fn no_second_reply_for_record_only_comment() {
    let db = local();
    let id = task(&db, "测试");
    let c = apply(
        &db,
        json!({"kind":"comment","id":id,"revision":1,"body":"已知悉"}),
    );
    let input = Input::Comment { task: id, id: c };
    db.run(input, |_| Ok(agent::empty_reply().replace("收到", "")))
        .unwrap();
    assert!(db.run(input, |_| Ok(plan("update", id))).is_err());
    assert_eq!(db.read().unwrap().comments.len(), 1)
}
#[test]
fn race_does_not_clobber_a_human_change() {
    let db = local();
    let id = task(&db, "内测");
    let input = send(&db, "周一提供名单");
    assert!(db
        .run(input, |_| {
            assert!(db.run(input, |_| panic!()).is_err());
            apply(
                &db,
                json!({"kind":"comment","id":id,"revision":1,"body":"先暂停"}),
            );
            Ok(plan("update", id))
        })
        .is_err());
    assert!(db.read().unwrap().tasks[0].description.is_empty());
    db.run(input, |_| Ok(plan("update", id))).unwrap();
    let r = db.read().unwrap().messages[1].receipt.unwrap();
    apply(
        &db,
        json!({"kind":"comment","id":id,"revision":3,"body":"确定"}),
    );
    assert!(db.apply(Action::Undo { id: r }).is_err())
}
#[test]
fn preference_source_edit_and_forget() {
    let db = local();
    for body in ["今天不排会", "习惯周三晚上不排会", "习惯周三晚上不排会"] {
        db.run(send(&db,body),|_|Ok(json!({"action":"none","task":0,"title":"","reply":"收到","description":"","memory":"周三晚上不排会"}).to_string())).unwrap();
    }
    let w = db.read().unwrap();
    assert_eq!(w.memories.len(), 1);
    assert_eq!(w.memories[0].message, Some(w.messages[2].id));
    let id = w.memories[0].id;
    apply(&db, json!({"kind":"memory","id":id,"body":"周四"}));
    db.run(send(&db, "我的习惯"), |ctx| {
        assert_eq!(ctx["preferences"][0], "周四");
        Ok(agent::empty_reply())
    })
    .unwrap();
    apply(&db, json!({"kind":"remove","entity":"memory","id":id}));
    assert!(db.read().unwrap().memories.is_empty())
}
#[test]
fn bounded_context_and_schema() {
    let db = local();
    task(&db, "内测安排");
    for i in 0..20 {
        task(&db, &format!("事项{i}"));
        send(&db, "旧消息");
    }
    db.run(send(&db, "内测安排"), |c| {
        assert_eq!(c["chat"].as_array().unwrap().len(), 20);
        assert_eq!(c["tasks"].as_array().unwrap().len(), 12);
        assert_eq!(c["tasks"][0]["title"], "内测安排");
        Ok(agent::empty_reply())
    })
    .unwrap();
    let s = schema();
    assert_eq!(s["additionalProperties"], false);
    assert_eq!(s["required"].as_array().unwrap().len(), 20);
    for key in ["report", "memoryCategory", "memoryTarget", "memoryBasis"] {
        assert!(s["required"].as_array().unwrap().contains(&json!(key)));
    }
}
#[test]
fn worker_result_attached_to_the_right_comment() {
    use crate::provider::Provider;
    use crate::team;
    let db = local();
    let id = task(&db, "评审");
    task(&db, "无关事项");
    apply(
        &db,
        json!({"kind":"memory","body":"全局偏好","usage":"always"}),
    );
    apply(
        &db,
        json!({"kind":"memory","body":"全局约定","category":"memory","usage":"always"}),
    );
    let c = apply(
        &db,
        json!({"kind":"comment","id":id,"revision":1,"body":"@研究员 整理记录"}),
    );
    let input = Input::Comment { task: id, id: c };
    let workers = || {
        serde_json::from_value(json!([{"name":"研究员","prompt":"整理文本","enabled":true,"provider":{"type":"ollama","model":"second"}}])).unwrap()
    };
    let main = || Provider::Ollama {
        model: "first".into(),
    };
    db.process(input, "first", |ctx| {
        team::route(ctx, main(), workers(), |provider, body| {
            if provider.label().contains("first") {
                assert_eq!(body["nominee"], "研究员");
                assert_eq!(body["preferences"][0], "全局偏好");
                assert_eq!(body["conventions"][0], "全局约定");
                assert!(body.get("editableMemory").is_none());
                return Ok(plan("delegate", id));
            }
            assert!(provider.label().contains("second"));
            assert!(!body.to_string().contains("全局偏好"));
            assert!(!body.to_string().contains("全局约定"));
            assert!(!body.to_string().contains("无关事项"));
            Ok(plan("none", 0))
        })
    })
    .unwrap();
    let data = db.read().unwrap();
    assert_eq!(data.docs.len(), 1);
    assert_eq!(data.docs[0].task, Some(id));
    let run = data.comments[1].run.as_ref().unwrap();
    assert_eq!(run.document, Some(data.docs[0].id));
    assert!(run.source.contains("研究员"));
    let user = apply(
        &db,
        json!({"kind":"comment","id":id,"revision":3,"body":"仅记录"}),
    );
    let mut calls = 0;
    assert!(db
        .process(Input::Comment { task: id, id: user }, "first", |ctx| {
            team::route(ctx, main(), workers(), |_, _| {
                calls += 1;
                Ok(plan("delegate", id))
            })
        })
        .is_err());
    assert_eq!(calls, 1);
    assert_eq!(db.read().unwrap().docs.len(), 1)
}

#[test]
#[ignore = "Sends synthetic tasks to the locally authenticated Codex. No real workspace data."]
fn live_umi_flow() {
    let db = local();
    let codex = crate::provider::discover()
        .into_iter()
        .find(|t| t.supported && t.name == "Codex CLI")
        .unwrap();
    let main = || crate::provider::Provider::Codex {
        effort: None,
        path: codex.path.clone(),
        model: None,
    };
    let agents = || {
        serde_json::from_value(json!([{"name":"研究员","prompt":"根据当前事项整理一段简短的中文文本。","enabled":true,"automatic":true,"provider":{"type":"codex","path":codex.path}}])).unwrap()
    };
    let ask = |text: &str| {
        crate::harness::run(
            &db,
            send(&db, text),
            main(),
            agents(),
            crate::provider::answer,
        )
        .unwrap()
    };
    ask("请帮我新建并跟进「春季试用」，目前由 umi 负责推进。下一步是收集反馈，明天下午三点提醒我核对。");
    let data = db.read().unwrap();
    assert_eq!(data.tasks.len(), 1);
    assert_eq!(data.tasks[0].status, "active");
    assert_eq!(data.dates.len(), 1);
    assert_eq!(data.dates[0].time, "15:00");
    assert_eq!(data.dates[0].task, Some(data.tasks[0].id));
    let id = data.messages[1].receipt.unwrap();
    db.apply(Action::Undo { id }).unwrap();
    assert!(db.read().unwrap().dates.is_empty());
    assert!(db.read().unwrap().tasks[0].archived);
    println!("PASS actual model: linked task, future reminder, undo");
    ask("请委派研究员给新事项「夏季试用」写一份两条的访谈提纲，产出一篇文本。");
    let data = db.read().unwrap();
    assert_eq!(data.docs.len(), 1);
    assert_eq!(
        data.comments.last().unwrap().run.as_ref().unwrap().document,
        Some(data.docs[0].id)
    );
    assert_eq!(data.messages.last().unwrap().task, data.docs[0].task);
    println!("PASS actual model: delegation, generated document, linked comment");
}

fn propose(db: &Store, body: &str, patch: Value) -> std::result::Result<(), String> {
    let mut v: Value = serde_json::from_str(&agent::empty_reply()).unwrap();
    for (k, value) in patch.as_object().unwrap() {
        v[k] = value.clone()
    }
    db.run(send(db, body), |_| Ok(v.to_string()))
}
#[test]
fn project_attachment_is_in_this_turn_only() {
    let db = local();
    let id = task(&db, "Experiment");
    let input = Input::Chat(apply(
        &db,
        json!({"kind":"note","body":"Review this\n\n引用资料《Project excerpt》\nSAMPLE_UNIQUE_87314","task":id}),
    ));
    db.run(input, |ctx| {
        assert!(ctx["input"]
            .as_str()
            .unwrap()
            .contains("SAMPLE_UNIQUE_87314"));
        Ok(agent::empty_reply())
    })
    .unwrap();
    db.run(send(&db, "Next"), |ctx| {
        assert!(!ctx.to_string().contains("SAMPLE_UNIQUE_87314"));
        Ok(agent::empty_reply())
    })
    .unwrap();
}
#[test]
fn retry_keeps_the_original_day_and_rejects_past_dates() {
    let db = local();
    let input = send(&db, "帮我建个明天晚上6点发布前端变更的任务");
    let Input::Chat(id) = input else {
        unreachable!()
    };
    db.lock()
        .unwrap()
        .execute(
            "UPDATE messages SET created=unixepoch('now','-2 days') WHERE id=?",
            [id],
        )
        .unwrap();
    assert!(db.run(input, |_| Err("private error".into())).is_err());
    assert!(!db.pending().unwrap()[0].stage.contains("private"));
    let day: String = db
        .lock()
        .unwrap()
        .query_row(
            "SELECT date(created,'unixepoch','localtime') FROM messages WHERE id=?",
            [id],
            |r| r.get(0),
        )
        .unwrap();
    assert!(db
        .run(input, |ctx| {
            assert!(ctx["localTime"].as_str().unwrap().starts_with(&day));
            Ok(plan("create", 0))
        })
        .is_err());
    assert_eq!(db.pending().unwrap()[0].stage, Error::Schedule.to_string());
    assert!(db.read().unwrap().tasks.is_empty());
}

#[test]
fn timed_task_without_a_schedule_verb() {
    let db = local();
    let tomorrow: String = db
        .lock()
        .unwrap()
        .query_row("SELECT date('now','localtime','+1 day')", [], |r| r.get(0))
        .unwrap();
    let text = "帮我再建一个明天晚上6点发布前端变更的任务";
    let mut plan = json!({"action":"create","title":"发布前端变更","day":tomorrow,"time":"18:00","kind":"日程","status":"mine","description":"发布前端变更"});
    let input = send(&db, text);
    let provider = crate::provider::Provider::Antigravity {
        path: "fixture".into(),
        model: None,
        effort: None,
    };
    let mut response: Value = serde_json::from_str(&agent::empty_reply()).unwrap();
    response
        .as_object_mut()
        .unwrap()
        .extend(plan.as_object().unwrap().clone());
    crate::harness::run(&db, input, provider, vec![], |_, req| {
        assert!(req.input.contains(text));
        Ok(response.to_string())
    })
    .unwrap();
    let w = db.read().unwrap();
    assert_eq!((w.tasks.len(), w.dates.len()), (1, 1));
    assert_eq!(w.dates[0].task, Some(w.tasks[0].id));
    assert_eq!(w.dates[0].time, "18:00");
    assert_eq!(w.dates[0].day, tomorrow);
    assert!(propose(
        &local(),
        "建个任务\n\n引用资料《README》\n明天晚上6点",
        plan.clone()
    )
    .is_err());
    plan["time"] = json!("06:00");
    let refused = local();
    assert!(propose(&refused, text, plan).is_err());
    assert!(refused.read().unwrap().tasks.is_empty());
    assert_eq!(
        refused.pending().unwrap()[0].stage,
        Error::Schedule.to_string()
    );
    let no_fields = local();
    propose(
        &no_fields,
        text,
        json!({"action":"create","title":"发布前端变更"}),
    )
    .unwrap();
    assert_eq!(no_fields.read().unwrap().dates[0].time, "18:00");
}

#[test]
fn linked_schedule_and_rollback() {
    let db = local();
    propose(&db,"帮我跟进内测，提醒我核对，可以吗？",json!({"action":"create","title":"春季内测","next":"收集反馈","steps":["访谈","访谈"],"day":"2099-01-02","time":"15:30","kind":"跟进"})).unwrap();
    let w = db.read().unwrap();
    let t = &w.tasks[0];
    assert_eq!(t.status, "active");
    assert_eq!(t.checklist.len(), 1);
    assert_eq!(t.properties["下一步"], "收集反馈");
    assert_eq!(w.dates[0].task, Some(t.id));
    assert_eq!(
        w.messages[1].run.as_ref().unwrap().date,
        Some(w.dates[0].id)
    );
    db.apply(Action::Undo {
        id: w.messages[1].receipt.unwrap(),
    })
    .unwrap();
    let w = db.read().unwrap();
    assert!(w.dates.is_empty() && w.tasks[0].archived);
    assert!(propose(
        &db,
        "帮我建事项",
        json!({"action":"create","title":"失败案例","day":"2099-02-29","time":"25:00"})
    )
    .is_err());
    assert_eq!(db.read().unwrap().tasks.len(), 1);
}
#[test]
fn schedule_receipts_do_not_erase_human_changes() {
    let db = local();
    let payload = json!({"action":"schedule","title":"对稿","day":"2099-01-03","time":"10:00"});
    propose(&db, "提醒我对稿", payload.clone()).unwrap();
    propose(&db, "提醒我对稿", payload).unwrap();
    let w = db.read().unwrap();
    assert_eq!(w.dates.len(), 1);
    let receipt = w.messages[1].receipt.unwrap();
    apply(
        &db,
        json!({"kind":"date","id":w.dates[0].id,"title":"改时间","day":"2099-01-04","time":"10:00","category":"提醒"}),
    );
    assert!(db.apply(Action::Undo { id: receipt }).is_err());
    assert_eq!(db.read().unwrap().dates[0].title, "改时间");
}
#[test]
fn status_checklist_next_undo_and_completion_gate() {
    let db = local();
    let id = task(&db, "改版");
    propose(
        &db,
        "转为进行中，补充清单",
        json!({"action":"update","task":id,"status":"active","next":"整理","steps":["整理"]}),
    )
    .unwrap();
    let w = db.read().unwrap();
    assert_eq!(w.tasks[0].status, "active");
    assert!(propose(
        &db,
        "标记完成",
        json!({"action":"update","task":id,"status":"done"})
    )
    .is_err());
    db.apply(Action::Undo {
        id: w.messages[1].receipt.unwrap(),
    })
    .unwrap();
    let w = db.read().unwrap();
    assert!(w.tasks[0].checklist.is_empty() && w.tasks[0].properties.is_empty());
    assert_eq!(w.tasks[0].status, "mine");
}
#[test]
fn no_claim_without_receipt_and_negations() {
    let db = local();
    propose(&db, "明天提醒我", json!({"reply":"已设置提醒。"})).unwrap();
    assert!(db.read().unwrap().messages[1].body.contains("没有可核对"));
    propose(
        &db,
        "先别设置提醒",
        json!({"action":"schedule","title":"测试","day":"2099-01-04","time":"18:00"}),
    )
    .unwrap();
    assert!(db.read().unwrap().dates.is_empty());
}
#[test]
fn local_followup_catches_up_once() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("test.db");
    let db = Store::open(&path).unwrap();
    let id = task(&db, "回访");
    propose(
        &db,
        "补充下一步",
        json!({"action":"update","task":id,"next":"收集建议","steps":["归档"]}),
    )
    .unwrap();
    for category in ["跟进", "提醒", "日程"] {
        apply(
            &db,
            json!({"kind":"date","title":"客户反馈","day":"2020-02-02","time":"15:00","category":category,"task":id}),
        );
    }
    drop(db);
    let db = Store::open(&path).unwrap();
    assert_eq!(db.review_due().unwrap(), 1);
    assert_eq!(db.review_due().unwrap(), 0);
    let w = db.read().unwrap();
    assert_eq!(w.comments.len(), 1);
    assert!(w.comments[0].body.contains("收集建议") && w.comments[0].body.contains("归档"));
    assert_eq!(w.dates.iter().filter(|d| d.acknowledged).count(), 1);
}
#[test]
fn recover_old_topic_and_previous_preference() {
    let db = local();
    let id = task(&db, "体验改版");
    apply(
        &db,
        json!({"kind":"comment","id":id,"revision":1,"body":"首屏布局设计"}),
    );
    for n in 0..14 {
        task(&db, &format!("其他{n}"));
    }
    db.run(send(&db, "首屏布局进展"), |ctx| {
        assert_eq!(ctx["tasks"][0]["id"], id);
        Ok(agent::empty_reply())
    })
    .unwrap();
    apply(
        &db,
        json!({"kind":"memory","body":"周三不排会","usage":"relevant"}),
    );
    db.run(send(&db, "周三安排"), |_| Ok(agent::empty_reply()))
        .unwrap();
    db.run(send(&db, "那天呢"), |ctx| {
        assert!(ctx.to_string().contains("周三不排会"));
        Ok(agent::empty_reply())
    })
    .unwrap();
}
#[test]
fn automatic_dispatch_is_scoped_and_requires_consent() {
    use crate::provider::Provider;
    let db = local();
    let id = task(&db, "采访");
    task(&db, "无关事项");
    let input = send(&db, "请整理采访");
    let try_route = |allow: bool| {
        db.process(input,"main",|ctx|{
   let workers=serde_json::from_value(json!([{"name":"研究员","enabled":true,"automatic":allow,"prompt":"归纳","provider":{"type":"ollama","model":"worker"}}])).unwrap();
   crate::team::route(ctx,Provider::Ollama{model:"main".into()},workers,|_,ctx|{
     if ctx["mode"]=="worker"{assert!(allow);assert!(!ctx.to_string().contains("无关事项"));assert!(ctx.get("chat").is_none());Ok(plan("none",0))}
     else{Ok(plan("delegate",id))}
   })
 })
    };
    assert!(try_route(false).is_err());
    try_route(true).unwrap();
    let w = db.read().unwrap();
    assert_eq!(w.docs[0].task, Some(id));
    assert_eq!(w.comments.len(), 1);
    assert_eq!(w.messages[1].task, Some(id));
}

#[test]
fn draft_continuation_needs_permission_and_matching_task() {
    let db = local();
    let first = task(&db, "摘要");
    let second = task(&db, "别的事项");
    let run = |id: i64, allowed: bool, expected: bool| {
        let workers=serde_json::from_value(json!([{"name":"写作","prompt":"写文章","enabled":true,"resume":allowed,"provider":{"type":"ollama","model":"writer"}}])).unwrap();
        let title = if id == first {
            "摘要"
        } else {
            "别的事项"
        };
        let request = format!("@写作 接着整理「{title}」");
        crate::harness::run(&db,send(&db,&request),crate::provider::Provider::Ollama{model:"main".into()},workers,|_,request|{
 let ctx:Value=serde_json::from_str(&request.input).unwrap();
 if ctx["mode"]=="worker"{
 assert_eq!(request.phase,crate::harness::Phase::Delegating);
 assert_eq!(ctx["scope"],id);
 assert_eq!(ctx["previousDraft"].is_object(),expected);
 if expected{assert_eq!(ctx["previousDraft"]["body"],"成果正文");}
 return Ok(json!({"action":"none","title":"摘要","reply":"成果正文","description":"","task":0,"memory":""}).to_string())
 }
 Ok(plan("delegate",id))
 }).unwrap();
    };
    run(first, false, false);
    run(first, false, false);
    run(second, true, false);
    run(first, true, true);
}
#[test]
fn follow_up_keeps_options_and_complete_exchanges() {
    let db = local();
    for i in 0..9 {
        db.run(send(&db, &format!("第{i}次输入")), |_| {
            Ok(agent::empty_reply())
        })
        .unwrap();
    }
    let reply = format!(
        "第一种方案为线下，{}第二种方案为异步审阅",
        "详细说明".repeat(390)
    );
    db.run(send(&db, "有哪些可选方案"), |_| {
        Ok(
            json!({"action":"none","title":"","task":0,"reply":reply,"description":"","memory":""})
                .to_string(),
        )
    })
    .unwrap();
    db.run(send(&db, "按第二个方案来"), |ctx| {
        let turns = ctx["chat"].as_array().unwrap();
        assert!(turns.len() > 6);
        assert_eq!(turns.last().unwrap()["body"], reply);
        assert!(turns.chunks(2).all(|turn| turn.len() == 2
            && turn[0]["role"] == "user"
            && turn[1]["role"] == "assistant"));
        Ok(agent::empty_reply())
    })
    .unwrap();
}
#[test]
fn scoped_chat_cannot_pull_global_history() {
    let db = local();
    let id = task(&db, "试飞");
    send(&db, "白鹭春季试飞的私聊内容");
    let current = Input::Chat(apply(
        &db,
        json!({"kind":"note","body":"白鹭春季试飞","task":id}),
    ));
    db.run(current, |ctx| {
        assert!(ctx["chat"].as_array().unwrap().is_empty());
        assert!(ctx.get("earlier").is_none());
        Ok(agent::empty_reply())
    })
    .unwrap();
}
#[test]
fn comment_file_draft_is_only_a_scoped_document() {
    for (body, title, target, expected) in [
        (
            "请把这次讨论整理成 Markdown 文档，保存到目录",
            "notes.md",
            1,
            true,
        ),
        ("please save notes.md", "notes.md", 0, true),
        ("不要保存文件", "notes.md", 1, false),
        ("先看看", "notes.md", 1, false),
        ("请保存文件", "notes.md", 2, false),
        ("请保存文件", "../other.md", 1, false),
        ("请保存文件", "notes.exe", 1, false),
    ] {
        let db = local();
        let id = task(&db, "整理记录");
        task(&db, "另一个事项");
        let c = apply(
            &db,
            json!({"kind":"comment","id":id,"body":body,"revision":1}),
        );
        let run=db.run(Input::Comment{task:id,id:c}, |_| Ok(json!({"action":"prepare_file","title":title,"task":target,"description":"record\n","day":"2030-01-01","time":"09:00","memory":"","reply":"Already written"}).to_string()));
        let w = db.read().unwrap();
        assert!(w.dates.is_empty());
        assert_eq!(w.docs.len(), usize::from(expected), "{body}: {run:?}");
        assert_eq!(
            db.lock()
                .unwrap()
                .query_row("SELECT COUNT(*) FROM tool_runs", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        if expected {
            run.unwrap();
            assert_eq!(w.docs[0].body, "record\n");
            assert_eq!(w.docs[0].task, Some(id));
            let comment = w.comments.last().unwrap();
            assert_eq!(comment.run.as_ref().unwrap().document, Some(w.docs[0].id));
            assert!(!comment.body.contains("Already written"));
        }
    }
}

fn folder_fixture() -> (crate::harness::Profile, tempfile::TempDir) {
    let (folders, temp) = crate::tools::browse::Folders::fixture();
    let root = temp.path().join("orchard");
    std::fs::create_dir(&root).unwrap();
    std::fs::write(root.join("varieties.md"), "Pear = Sunbeam-7469.").unwrap();
    (
        crate::harness::Profile {
            nickname: None,
            folders: Some(folders),
        },
        temp,
    )
}

#[test]
fn model_drives_read_only_pi_tools() {
    use crate::{harness, provider::Provider};
    let db = local();
    let (profile, _temp) = folder_fixture();
    let mut turn = 0;
    harness::run_named(&db,send(&db,"梨的品种代号是什么？"),Provider::Ollama{model:"fixture".into()},vec![],profile,|_,req|{
        let context:Value=serde_json::from_str(&req.input).unwrap();
        assert!(req.schema["properties"]["path"].is_object());
        let results=&context["localResults"];
        assert_eq!(results.as_array().unwrap().len(),turn);
        turn+=1;
        let (action,path,query)=match turn{
            1=>("list_directory","~",""),
            2=>{assert!(results.to_string().contains("orchard"));("search_files","~/orchard",".md")},
            3=>{assert!(results.to_string().contains("varieties.md"));("read_file","~/orchard/varieties.md","")},
            4=>{assert_eq!(req.phase,harness::Phase::ReadingLocal);
                assert!(results.to_string().contains("Sunbeam-7469"));
                return Ok(json!({"action":"none","reply":"核对完毕","memory":"do not save file contents","path":"","query":"","offset":0}).to_string())
            },
            _=>unreachable!()
        };
        Ok(json!({"action":action,"path":path,"query":query,"offset":0}).to_string())
    }).unwrap();
    assert_eq!(turn, 4);
    let data = db.read().unwrap();
    assert_eq!(data.messages.len(), 2);
    assert_eq!(data.messages[1].body, "核对完毕");
    assert!(data.tasks.is_empty());
    assert!(data.memories.is_empty());
}

#[test]
fn local_reads_cannot_write_or_run_without_a_grant() {
    for enabled in [true, false] {
        let db = local();
        let (profile, _temp) = folder_fixture();
        let mut turns = 0;
        let result = crate::harness::run_named(
            &db,
            send(&db, "查阅目录"),
            crate::provider::Provider::Ollama {
                model: "fixture".into(),
            },
            vec![],
            if enabled { profile } else { Default::default() },
            |_, req| {
                turns += 1;
                if turns == 1 {
                    assert_eq!(req.schema["properties"]["path"].is_object(), enabled);
                    return Ok(json!({"action":"list_directory","path":"~"}).to_string());
                }
                Ok(plan("create", 0))
            },
        );
        assert!(result.is_err());
        assert_eq!(turns, if enabled { 2 } else { 1 });
        assert!(db.read().unwrap().tasks.is_empty());
    }
}

#[test]
#[ignore = "Sends only synthetic fixtures to the signed-in Codex CLI"]
fn live_local_files() {
    let db = local();
    let (profile, _temp) = folder_fixture();
    let codex = crate::provider::discover()
        .into_iter()
        .find(|t| t.supported && t.name == "Codex CLI")
        .unwrap();
    let mut calls = 0;
    crate::harness::run_named(
        &db,
        send(
            &db,
            "家目录里那份果园的品种笔记，梨对应的代号是什么？只回答代号。",
        ),
        crate::provider::Provider::Codex {
            effort: None,
            path: codex.path,
            model: None,
        },
        vec![],
        profile,
        |model, req| {
            let answer = crate::provider::answer(model, req)?;
            let plan: Value = serde_json::from_str(&answer).unwrap();
            if let Some(name) = plan["action"]
                .as_str()
                .filter(|n| crate::tools::browse::NAMES.contains(n))
            {
                println!("requested {name}");
                calls += 1;
            }
            Ok(answer)
        },
    )
    .unwrap();
    assert!(calls >= 1);
    assert!(db.read().unwrap().messages[1].body.contains("Sunbeam-7469"));
}

#[test]
fn chat_report_and_summary_commit_together_without_a_task() {
    let db = local();
    let full = "## 依据\n\n- **索引**\n- 日志";
    propose(
        &db,
        "整理分析",
        json!({"report":full,"reply":"耗时主要在索引。","title":"耗时分析","task":999}),
    )
    .unwrap();
    let w = db.read().unwrap();
    assert!(w.tasks.is_empty() && w.comments.is_empty());
    assert_eq!(w.docs.len(), 1);
    assert_eq!(w.docs[0].task, None);
    assert_eq!(w.docs[0].body, full);
    let m = w.messages.last().unwrap();
    assert_eq!(m.body, "耗时主要在索引。");
    assert_eq!(m.run.as_ref().unwrap().document, Some(w.docs[0].id));
    propose(
        &db,
        "哪个？",
        json!({"action":"clarify","report":"ignored","reply":"你指哪个项目？"}),
    )
    .unwrap();
    assert_eq!(db.read().unwrap().docs.len(), 1);
}
#[test]
fn invalid_report_cannot_leave_an_orphan_document() {
    let db = local();
    assert!(propose(
        &db,
        "整理分析",
        json!({"reply":"x\0y","report":"body","title":"报告"})
    )
    .is_err());
    assert!(db.read().unwrap().docs.is_empty());
}

#[test]
#[ignore = "Sends synthetic notes to the configured local Antigravity CLI"]
fn live_report_delivery() {
    let db = local();
    let tool = crate::provider::discover()
        .into_iter()
        .find(|t| t.supported && t.name == "Antigravity CLI")
        .unwrap();
    let provider = crate::provider::Provider::Antigravity {
        effort: None,
        path: tool.path,
        model: None,
    };
    let (profile, _dir) = folder_fixture();
    crate::harness::run_named(&db,send(&db,"根据这些测试记录做一份性能分析，含数据表、原因、优化建议、风险和验证步骤。冷启动 3200ms，热启动 800ms，索引耗时分别为 2500ms 和 100ms。只用这组数据。"),provider,vec![],profile,crate::provider::answer).unwrap();
    let w = db.read().unwrap();
    let m = w.messages.last().unwrap();
    println!(
        "summary chars={} docs={} report chars={} tasks={}",
        m.body.chars().count(),
        w.docs.len(),
        w.docs.first().map_or(0, |d| d.body.chars().count()),
        w.tasks.len()
    );
    assert_eq!(w.docs.len(), 1);
    assert_eq!(m.run.as_ref().unwrap().document, Some(w.docs[0].id));
    assert!(
        (w.docs[0].body.contains("3200")
            || w.docs[0].body.contains("3,200")
            || w.docs[0].body.contains("3.2"))
            && m.body.chars().count() < 100
            && w.tasks.is_empty()
    );
}

#[test]
fn direct_report_follow_up_is_scoped_and_bounded() {
    let db = local();
    let text = "model draft line\n".repeat(2800);
    propose(
        &db,
        "写报告",
        json!({"reply":"主要差异在启动。","report":text,"title":"启动报告"}),
    )
    .unwrap();
    let id = db.read().unwrap().messages.last().unwrap().id;
    db.run(send(&db, "把第二段改一下"), |ctx| {
        assert_eq!(ctx["previousReport"]["title"], "启动报告");
        assert_eq!(ctx["previousReport"]["truncated"], true);
        Ok(agent::empty_reply())
    })
    .unwrap();
    db.run(send(&db, "周一有什么安排"), |ctx| {
        assert!(ctx.get("previousReport").is_none());
        Ok(agent::empty_reply())
    })
    .unwrap();
    db.run(
        send(
            &db,
            &format!("再聊一下\n\n引用资料《消息 #{id} · umi》\n主要差异在启动。"),
        ),
        |ctx| {
            assert_eq!(ctx["previousReport"]["title"], "启动报告");
            Ok(agent::empty_reply())
        },
    )
    .unwrap();
}
