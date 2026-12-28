use super::*;
use crate::db::{Action as Change, Store};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    sync::mpsc,
    thread,
};
use tempfile::{Builder, TempDir};

pub(super) fn temp() -> TempDir {
    // Use a real path in fixtures. On Windows TEMP can contain a DOS short
    // name and canonicalize returns a verbatim prefix that grants reject.
    let base = std::env::temp_dir().canonicalize().unwrap();
    #[cfg(windows)]
    let base = {
        let full = base.to_str().unwrap();
        Path::new(full.strip_prefix(r"\\?\").unwrap_or(full))
    };
    Builder::new()
        .prefix("umi-tools-")
        .tempdir_in(base)
        .unwrap()
}
fn task_db(path: &Path) -> Db {
    let db = Arc::new(Store::open(path).unwrap());
    db.apply(Change::Create {
        title: "Sample".into(),
        source: None,
        space: None,
        parent: None,
        status: None,
        description: None,
    })
    .unwrap();
    db
}
fn fixture() -> Tools {
    Tools::new(task_db(Path::new(":memory:"))).unwrap()
}
fn grants(folder: &TempDir) -> Grants {
    Grants {
        root: folder.path().display().to_string(),
        read: true,
        create: true,
        count: true,
        skill: true,
        ..Default::default()
    }
}
fn enable(tools: &Tools, grants: Grants) {
    tools
        .dispatch(Command::Configure {
            revision: 0,
            grants,
        })
        .unwrap();
}
fn preview(tools: &Tools, action: Action) -> Result<Value> {
    tools.dispatch(Command::Preview {
        task: 1,
        revision: tools.db.read().unwrap().tasks[0].revision,
        policy: 1,
        action,
    })
}
fn approve(tools: &Tools, view: &Value) -> Result<Value> {
    tools.dispatch(Command::Approve {
        id: view["id"].as_i64().unwrap(),
        ticket: view["ticket"].as_str().unwrap().to_owned(),
    })
}
fn history(tools: &Tools) -> Value {
    tools.dispatch(Command::History { task: 1 }).unwrap()
}
fn create() -> Action {
    Action::Create {
        path: "out.md".into(),
        body: "sample content\n".into(),
        source: None,
        language: receipt::Language::Chinese,
    }
}

#[test]
fn off_by_default_and_strict_commands() {
    let tools = fixture();
    let state = tools.dispatch(Command::Policy).unwrap();
    assert_eq!(state["grants"], json!(Grants::default()));
    assert_eq!(
        tools.dispatch(Command::Preview {
            task: 1,
            revision: 1,
            policy: 0,
            action: create()
        }),
        Err(Error::Disabled)
    );
    assert!(history(&tools).as_array().unwrap().is_empty());
    for action in [
        json!({"kind":"shell","program":"anything"}),
        json!({"kind":"count","path":"a.md","args":[]}),
        json!({"kind":"read","path":"a.md","root":"ignored"}),
    ] {
        assert!(serde_json::from_value::<Action>(action).is_err());
    }
    assert!(serde_json::from_value::<Command>(
        json!({"kind":"approve","id":1,"ticket":"x","action":{}})
    )
    .is_err());
}

#[test]
fn approval_is_single_use_and_output_is_not_in_history() {
    let root = temp();
    let tools = fixture();
    enable(&tools, grants(&root));
    let view = preview(&tools, create()).unwrap();
    let path = root.path().join("out.md");
    assert!(!path.exists());
    assert_eq!(view["details"], "sample content\n");
    assert_eq!(
        tools.dispatch(Command::Approve {
            id: 1,
            ticket: "wrong".into()
        }),
        Err(Error::Stale)
    );
    approve(&tools, &view).unwrap();
    assert_eq!(approve(&tools, &view), Err(Error::Stale));
    let view = preview(&tools, create()).unwrap();
    assert_eq!(approve(&tools, &view), Err(Error::Exists));
    assert_eq!(fs::read_to_string(path).unwrap(), "sample content\n");
    let read = preview(
        &tools,
        Action::Read {
            path: "out.md".into(),
        },
    )
    .unwrap();
    assert_eq!(approve(&tools, &read).unwrap(), "sample content\n");
    let count = preview(
        &tools,
        Action::Count {
            path: "out.md".into(),
        },
    )
    .unwrap();
    let result = approve(&tools, &count).unwrap();
    assert_eq!(
        result.as_str().unwrap().split_whitespace().next(),
        Some("1")
    );
    let log = history(&tools);
    assert_eq!(log[0]["state"], "succeeded");
    assert!(log[1]["digest"].is_null());
    assert!(log[1]["bytes"].is_null());
    assert_eq!(log[3]["digest"].as_str().unwrap().len(), 64);
    assert_eq!(log[3]["bytes"], 15);
    assert_eq!(log[3]["target"], "out.md");
    assert!(!log.to_string().contains(root.path().to_str().unwrap()));
    let records = tools.db.read().unwrap();
    assert_eq!(records.comments.len(), 1);
    assert_eq!(records.comments[0].body, "已创建 out.md · 执行 #1");
    assert_eq!(records.comments[0].role, "assistant");
    assert_eq!(records.tasks[0].revision, 2);
    assert!(records.pending.is_empty());
    assert_eq!(log[2]["reason"], "exists");
    assert!(!log.to_string().contains("sample content"));
    assert!(!log.to_string().contains(read["ticket"].as_str().unwrap()));
    assert_eq!(
        tools.dispatch(Command::History { task: 2 }).unwrap(),
        json!([])
    );
}

#[test]
fn expired_cancelled_replaced_and_revoked_approvals_do_not_write() {
    let root = temp();
    let tools = fixture();
    enable(&tools, grants(&root));
    let old = preview(&tools, create()).unwrap();
    let view = preview(&tools, create()).unwrap();
    assert_eq!(approve(&tools, &old), Err(Error::Stale));
    tools
        .dispatch(Command::Cancel {
            id: view["id"].as_i64().unwrap(),
        })
        .unwrap();
    assert_eq!(approve(&tools, &view), Err(Error::Stale));
    let view = preview(&tools, create()).unwrap();
    tools
        .session
        .lock()
        .unwrap()
        .pending
        .as_mut()
        .unwrap()
        .expires = Instant::now();
    assert_eq!(approve(&tools, &view), Err(Error::Stale));
    let view = preview(&tools, create()).unwrap();
    tools
        .dispatch(Command::Configure {
            revision: 1,
            grants: Grants::default(),
        })
        .unwrap();
    assert_eq!(approve(&tools, &view), Err(Error::Stale));
    assert_eq!(
        tools.dispatch(Command::Configure {
            revision: 1,
            grants: grants(&root)
        }),
        Err(Error::Stale)
    );
    assert!(!root.path().join("out.md").exists());
}

#[test]
fn task_change_or_restart_invalidates_work_and_forgets_grants() {
    let root = temp();
    let path = root.path().join("fixture.sqlite");
    let tools = Tools::new(task_db(&path)).unwrap();
    enable(&tools, grants(&root));
    let view = preview(&tools, create()).unwrap();
    tools
        .db
        .apply(Change::Comment {
            id: 1,
            revision: 1,
            body: "Edit".into(),
        })
        .unwrap();
    assert_eq!(approve(&tools, &view), Err(Error::Stale));
    assert_eq!(history(&tools)[0]["state"], "cancelled");
    assert_eq!(
        tools.dispatch(Command::Preview {
            task: 1,
            revision: 1,
            policy: 1,
            action: create()
        }),
        Err(Error::Stale)
    );
    let view = tools
        .dispatch(Command::Preview {
            task: 1,
            revision: 2,
            policy: 1,
            action: create(),
        })
        .unwrap();
    tools
        .db
        .lock()
        .unwrap()
        .execute(
            "UPDATE tool_runs SET state='running' WHERE state='preview'",
            [],
        )
        .unwrap();
    drop(tools);
    let tools = Tools::new(Arc::new(Store::open(&path).unwrap())).unwrap();
    assert_eq!(approve(&tools, &view), Err(Error::Stale));
    assert_eq!(history(&tools)[0]["state"], "interrupted");
    assert_eq!(
        tools.dispatch(Command::Policy).unwrap()["grants"],
        json!(Grants::default())
    );
    assert!(!root.path().join("out.md").exists());
}

#[test]
fn migration_from_v8_keeps_existing_tasks_and_rolls_back_on_error() {
    let root = temp();
    let path = root.path().join("fixture.sqlite");
    let db = Connection::open(&path).unwrap();
    for migration in [
        include_str!("../../migrations/001.sql"),
        include_str!("../../migrations/002.sql"),
        include_str!("../../migrations/003.sql"),
        include_str!("../../migrations/004.sql"),
        include_str!("../../migrations/005.sql"),
        include_str!("../../migrations/006.sql"),
        include_str!("../../migrations/007.sql"),
        include_str!("../../migrations/008.sql"),
    ] {
        db.execute_batch(migration).unwrap();
    }
    db.execute_batch(
        "INSERT INTO tasks(title,status) VALUES('Sample','active'); CREATE TABLE tool_runs(x);",
    )
    .unwrap();
    drop(db);
    assert!(Store::open(&path).is_err());
    let db = Connection::open(&path).unwrap();
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        8
    );
    db.execute_batch("DROP TABLE tool_runs;").unwrap();
    drop(db);
    let tools = Tools::new(Arc::new(Store::open(&path).unwrap())).unwrap();
    assert_eq!(tools.db.read().unwrap().tasks[0].title, "Sample");
    assert_eq!(history(&tools), json!([]));
}

#[test]
fn rejects_escape_names_links_and_oversized_files() {
    let root = temp();
    let outside = temp();
    let mut grant = grants(&root);
    grant.check().unwrap();
    for bad in [
        "",
        "/a.md",
        "../a.md",
        "sub/../../a.md",
        "a//b.md",
        "a/./b.md",
        "./a.md",
        r"C:\file.md",
        "a.md:other.txt",
        ".hidden/a.txt",
        "x.sh",
        "x.md;cmd",
        ".env",
        "NUL.txt",
        "a%2fb.txt",
        "a\0.md",
    ] {
        assert!(local::target(&grant, bad).is_err(), "{bad}");
    }
    let private = outside.path().join("data.md");
    fs::write(&private, "outside").unwrap();
    fs::hard_link(&private, root.path().join("hard.md")).unwrap();
    assert_eq!(local::read(&grant, "hard.md"), Err(Error::File));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&private, root.path().join("sym.md")).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("dir")).unwrap();
        assert_eq!(local::read(&grant, "sym.md"), Err(Error::File));
        assert!(local::create(&grant, "dir/out.md", "test").is_err());
        assert!(!outside.path().join("out.md").exists());
    }
    fs::write(root.path().join("large.txt"), "x".repeat(LIMIT + 1)).unwrap();
    assert_eq!(local::read(&grant, "large.txt"), Err(Error::Limit));
    assert_eq!(
        local::create(&grant, "too.txt", &"x".repeat(LIMIT + 1)),
        Err(Error::Limit)
    );
    assert_eq!(
        remaining(Instant::now() - Duration::from_secs(1)),
        Err(Error::Timeout)
    );
}

#[test]
fn replacing_an_approved_directory_revokes_access() {
    let root = temp();
    let path = root.path().join("folder");
    fs::create_dir(&path).unwrap();
    let tools = fixture();
    enable(
        &tools,
        Grants {
            root: path.display().to_string(),
            create: true,
            ..Default::default()
        },
    );
    let view = preview(&tools, create()).unwrap();
    fs::rename(&path, root.path().join("previous")).unwrap();
    fs::create_dir(&path).unwrap();
    assert_eq!(approve(&tools, &view), Err(Error::Folder));
    assert!(!path.join("out.md").exists());
}

fn receive(listener: &TcpListener) -> (TcpStream, String, Value) {
    let (socket, _) = listener.accept().unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut reader = BufReader::new(socket);
    let mut headers = String::new();
    loop {
        let mut line = String::new();
        assert!(reader.read_line(&mut line).unwrap() > 0);
        if line.trim().is_empty() {
            break;
        }
        headers.push_str(&line.to_ascii_lowercase());
    }
    let size = headers
        .lines()
        .find_map(|s| s.strip_prefix("content-length:"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let mut buf = vec![0; size];
    reader.read_exact(&mut buf).unwrap();
    (
        reader.into_inner(),
        headers,
        serde_json::from_slice(&buf).unwrap(),
    )
}
fn answer(mut socket: TcpStream, status: &str, headers: &str, body: &str) {
    write!(
        socket,
        "HTTP/1.1 {status}\r\n{headers}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
}
fn listener() -> (TcpListener, String) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/mcp", server.local_addr().unwrap());
    (server, url)
}
fn mcp_grants(url: String) -> Grants {
    Grants {
        endpoint: url,
        allow: vec!["echo".into()],
        ..Default::default()
    }
}
#[test]
fn mcp_uses_only_the_reviewed_arguments_and_loopback_session() {
    let (server, url) = listener();
    let tools = fixture();
    enable(&tools, mcp_grants(url));
    assert_eq!(
        preview(
            &tools,
            Action::Call {
                name: "other".into(),
                arguments: json!({})
            }
        ),
        Err(Error::Disabled)
    );
    let view = preview(
        &tools,
        Action::Call {
            name: "echo".into(),
            arguments: json!({"text":"sample"}),
        },
    )
    .unwrap();
    let worker = thread::spawn(move || {
        for (index, method) in [
            "initialize",
            "notifications/initialized",
            "tools/list",
            "tools/call",
        ]
        .iter()
        .enumerate()
        {
            let (stream, headers, body) = receive(&server);
            assert!(headers.starts_with("post /mcp "));
            assert!(!headers.contains("authorization:"));
            assert!(headers.contains("accept: application/json, text/event-stream"));
            assert_eq!(body["method"], *method);
            assert_eq!(body["jsonrpc"], "2.0");
            if index > 0 {
                assert!(headers.contains("mcp-session-id: fixture"));
                assert!(headers.contains("mcp-protocol-version: 2025-06-18"));
            }
            match index {
                0=>answer(stream,"200 OK","Content-Type: application/json\r\nMcp-Session-Id: fixture",
                    &json!({"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18","capabilities":{"tools":{}}}}).to_string()),
                1=>{assert!(body.get("id").is_none());answer(stream,"202 Accepted","Content-Type: application/json","");},
                2=>answer(stream,"200 OK","Content-Type: text/event-stream",
                    "event: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"tools\":[{\"name\":\"echo\"}]}}\n\n"),
                _=>{
                    assert_eq!(body["params"],json!({"name":"echo","arguments":{"text":"sample"}}));
                    answer(stream,"200 OK","Content-Type: application/json",
                        &json!({"jsonrpc":"2.0","id":3,"result":{"content":[{"type":"text","text":"done"}]}}).to_string());
                }
            }
        }
    });
    let output = approve(&tools, &view).unwrap();
    worker.join().unwrap();
    assert!(output.as_str().unwrap().contains("done"));
    assert!(!history(&tools).to_string().contains("sample"));
}

#[test]
fn rejects_remote_urls_redirects_and_unexpected_payloads() {
    for url in [
        "http://localhost:1234/mcp",
        "https://127.0.0.1:1234/mcp",
        "http://127.0.0.1:80/mcp",
        "http://127.0.0.1:1234/mcp?x",
        "http://127.0.0.1:1234/../mcp",
        "http://user@127.0.0.1:1234/mcp",
        "http://example.invalid:1234/mcp",
        "http://127.0.0.1:1234/mcp#fragment",
    ] {
        assert_eq!(remote::endpoint(url), Err(Error::Invalid));
    }
    let (server, url) = listener();
    let worker = thread::spawn(move || {
        let (stream, _, _) = receive(&server);
        answer(stream, "307 Temporary Redirect", "Location: /elsewhere", "");
    });
    assert_eq!(remote::mcp(&url, None, || Ok(TIMEOUT)), Err(Error::Network));
    worker.join().unwrap();
    let (server, url) = listener();
    let worker = thread::spawn(move || {
        let (stream, _, _) = receive(&server);
        answer(
            stream,
            "200 OK",
            "Content-Type: application/json",
            r#"{"id":2,"jsonrpc":"2.0","result":{}}"#,
        );
    });
    assert_eq!(
        remote::mcp(&url, None, || Ok(TIMEOUT)),
        Err(Error::Protocol)
    );
    worker.join().unwrap();
}

#[test]
fn cancelling_during_handshake_blocks_the_next_request() {
    let (server, url) = listener();
    let tools = fixture();
    enable(&tools, mcp_grants(url));
    let view = preview(&tools, Action::List).unwrap();
    let run = tools.clone();
    let (tx, rx) = mpsc::channel();
    let worker = thread::spawn(move || tx.send(approve(&run, &view)).unwrap());
    let (stream, _, _) = receive(&server);
    tools.dispatch(Command::Cancel { id: 1 }).unwrap();
    answer(stream,"200 OK","Content-Type: application/json",
        &json!({"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18","capabilities":{"tools":{}}}}).to_string());
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(3)).unwrap(),
        Err(Error::Cancelled)
    );
    worker.join().unwrap();
    assert_eq!(history(&tools)[0]["state"], "cancelled");
    assert_eq!(history(&tools)[0]["reason"], "stopped");
}

#[test]
fn skill_is_reviewed_as_text_and_only_the_snapshot_goes_to_ollama() {
    let root = temp();
    let tools = fixture();
    enable(&tools, grants(&root));
    fs::write(
        root.path().join("SKILL.md"),
        "---\nname: test\n---\nSummarize",
    )
    .unwrap();
    let view = preview(
        &tools,
        Action::Skill {
            path: "SKILL.md".into(),
            model: "test:1".into(),
            agent: "Editor".into(),
            role: "Edit".into(),
            input: "sample".into(),
        },
    )
    .unwrap();
    fs::write(root.path().join("SKILL.md"), "changed").unwrap();
    let (server, url) = listener();
    let worker = thread::spawn(move || {
        let (stream, headers, body) = receive(&server);
        assert!(headers.starts_with("post /api/chat "));
        assert_eq!(body["model"], "test:1");
        let payload: Value =
            serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert!(payload["skill"].as_str().unwrap().contains("Summarize"));
        assert_eq!(payload["role"], "Edit");
        assert_eq!(payload["input"], "sample");
        assert!(payload.get("task").is_none());
        assert!(body.get("tools").is_none());
        answer(
            stream,
            "200 OK",
            "Content-Type: application/json",
            r#"{"message":{"content":"fixture text"}}"#,
        );
    });
    let url = url.replace("/mcp", "/api/chat");
    let output = remote::skill(&url, "test:1", view["details"].as_str().unwrap(), TIMEOUT).unwrap();
    worker.join().unwrap();
    assert_eq!(output, "fixture text");
}

#[test]
fn network_deadline_and_result_limits_are_enforced() {
    let (server, url) = listener();
    let worker = thread::spawn(move || {
        let (_stream, _, _) = receive(&server);
        thread::sleep(Duration::from_millis(450));
    });
    assert_eq!(
        remote::mcp(&url, None, || Ok(Duration::from_millis(200))),
        Err(Error::Timeout)
    );
    worker.join().unwrap();

    let (server, url) = listener();
    let worker = thread::spawn(move || {
        let (stream, _, _) = receive(&server);
        answer(
            stream,
            "200 OK",
            "Content-Type: text/event-stream",
            &format!("data: {}\n\n", "x".repeat(128 * 1024)),
        );
    });
    assert_eq!(remote::mcp(&url, None, || Ok(TIMEOUT)), Err(Error::Limit));
    worker.join().unwrap();
}

#[test]
fn each_file_permission_is_separate_and_closed_tasks_remain_read_only() {
    let root = temp();
    let tools = fixture();
    enable(
        &tools,
        Grants {
            root: root.path().display().to_string(),
            count: true,
            ..Default::default()
        },
    );
    assert_eq!(preview(&tools, create()), Err(Error::Disabled));
    assert_eq!(
        preview(
            &tools,
            Action::Read {
                path: "sample.txt".into()
            }
        ),
        Err(Error::Disabled)
    );
    let view = preview(
        &tools,
        Action::Count {
            path: "sample.txt".into(),
        },
    )
    .unwrap();
    tools
        .db
        .lock()
        .unwrap()
        .execute("UPDATE tasks SET archived=1 WHERE id=1", [])
        .unwrap();
    assert_eq!(approve(&tools, &view), Err(Error::Stale));
    assert_eq!(
        preview(
            &tools,
            Action::Count {
                path: "sample.txt".into()
            }
        ),
        Err(Error::Stale)
    );
    assert_eq!(history(&tools)[0]["state"], "cancelled");
}

fn draft(tools: &Tools) {
    tools
        .db
        .lock()
        .unwrap()
        .execute_batch(
            "
      INSERT INTO tasks(title,status) VALUES('Other','active');
      INSERT INTO comments(task,body) VALUES(1,'prepare a file');
      INSERT INTO docs(title,body,kind,task) VALUES('out.md','sample draft','文档',1);
      INSERT INTO receipts(comment,task,document,source,elapsed,outcome,revision)
        VALUES(1,1,1,'fixture',10,'prepare_file',0);
      INSERT INTO comments(task,body,role,receipt) VALUES(1,'draft ready','assistant',1);
    ",
        )
        .unwrap();
}
fn draft_action(source: i64) -> Action {
    Action::Create {
        path: "out.md".into(),
        body: "sample draft".into(),
        source: Some(source),
        language: receipt::Language::English,
    }
}
#[test]
fn proposed_files_require_a_matching_draft_and_explicit_confirmation() {
    let root = temp();
    let tools = fixture();
    enable(&tools, grants(&root));
    draft(&tools);
    for (task, source) in [(1, 1), (2, 2), (1, 999)] {
        assert_eq!(
            tools.dispatch(Command::Preview {
                task,
                revision: 1,
                policy: 1,
                action: draft_action(source)
            }),
            Err(Error::Stale)
        );
    }
    let view = preview(&tools, draft_action(2)).unwrap();
    assert_eq!(view["source"], 2);
    assert_eq!(view["details"], "sample draft");
    assert_eq!(history(&tools)[0]["target"], "");
    assert!(!root.path().join("out.md").exists());
    assert_eq!(tools.db.read().unwrap().comments.len(), 2);
    tools
        .dispatch(Command::Cancel {
            id: view["id"].as_i64().unwrap(),
        })
        .unwrap();
    assert_eq!(approve(&tools, &view), Err(Error::Stale));
    assert_eq!(history(&tools)[0]["reason"], "");
    assert!(!root.path().join("out.md").exists());
    let view = preview(&tools, draft_action(2)).unwrap();
    let output = approve(&tools, &view).unwrap();
    assert_eq!(output["name"], "out.md");
    assert_eq!(output["path"], root.path().join("out.md").to_str().unwrap());
    assert_eq!(output["comment"], 3);
    assert_eq!(approve(&tools, &view), Err(Error::Stale));
    let ws = tools.db.read().unwrap();
    assert_eq!(ws.comments.len(), 3);
    assert_eq!(ws.comments[2].task, 1);
    assert_eq!(ws.comments[2].body, "Created out.md · Run #2 · Comment #2");
    assert!(ws.pending.is_empty());
    assert!(ws.jobs.is_empty());
    assert_eq!(
        fs::read_to_string(root.path().join("out.md")).unwrap(),
        "sample draft"
    );
}
#[test]
fn changed_draft_invalidates_preview_even_without_a_task_edit() {
    let root = temp();
    let tools = fixture();
    enable(&tools, grants(&root));
    draft(&tools);
    let view = preview(&tools, draft_action(2)).unwrap();
    tools
        .db
        .lock()
        .unwrap()
        .execute("UPDATE docs SET body='changed' WHERE id=1", [])
        .unwrap();
    assert_eq!(approve(&tools, &view), Err(Error::Stale));
    assert!(!root.path().join("out.md").exists());
    assert_eq!(preview(&tools, draft_action(2)), Err(Error::Stale));
    assert_eq!(tools.db.read().unwrap().comments.len(), 2);
}

#[test]
fn successful_write_survives_receipt_failure_without_replaying() {
    for (table, operation) in [
        ("comments", "INSERT"),
        ("history", "INSERT"),
        ("tool_runs", "UPDATE OF digest"),
    ] {
        let root = temp();
        let tools = fixture();
        enable(&tools, grants(&root));
        let view = preview(&tools, create()).unwrap();
        tools.db.lock().unwrap().execute_batch(&format!(
            "CREATE TRIGGER fail_record BEFORE {operation} ON {table} BEGIN SELECT RAISE(ABORT,'fixture'); END;")).unwrap();
        let result = approve(&tools, &view).unwrap();
        assert_eq!(result["name"], "out.md");
        assert!(result["comment"].is_null());
        assert_eq!(history(&tools)[0]["reason"], "receiptMissing");
        assert_eq!(approve(&tools, &view), Err(Error::Stale));
        let ws = tools.db.read().unwrap();
        assert!(ws.comments.is_empty());
        assert_eq!(ws.tasks[0].revision, 1);
        assert_eq!(
            fs::read_to_string(root.path().join("out.md")).unwrap(),
            "sample content\n"
        );
    }
}
