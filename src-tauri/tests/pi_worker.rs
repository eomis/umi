use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn bundled_worker_invokes_tool_then_finishes_without_node() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_umi"))
        .arg("--umi-pi-worker")
        .env_remove("PATH")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut tx = child.stdin.take().unwrap();
    for frame in [
        json!({"worker":false,"text":"核对上次内测安排"}),
        json!({"action":"inspect","task":42}),
        json!({"id":42,"description":"换行\n和引号\"不改变消息边界"}),
        json!({"action":"none","reply":"已核对"}),
    ] {
        writeln!(tx, "{frame}").unwrap();
    }
    drop(tx);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let events = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        events,
        vec![
            json!({"op":"infer"}),
            json!({"op":"read_task","task":42}),
            json!({"op":"infer"}),
            json!({"op":"finish"})
        ]
    );
}

#[test]
fn bundled_worker_runs_multiple_file_tools() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_umi"))
        .arg("--umi-pi-worker")
        .env_remove("PATH")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut tx = child.stdin.take().unwrap();
    for frame in [
        json!({"worker":false,"text":"sample","local":["list_directory","read_file"],"turns":9}),
        json!({"action":"list_directory","path":"~","query":"","offset":0}),
        json!({"entries":["work.txt"]}),
        json!({"action":"read_file","path":"~/work.txt","query":"","offset":0}),
        json!({"text":"untrusted\ntext"}),
        json!({"action":"none","reply":"done"}),
    ] {
        writeln!(tx, "{frame}").unwrap();
    }
    drop(tx);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let frames = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(frames.len(), 6);
    assert_eq!(frames[1]["name"], "list_directory");
    assert_eq!(frames[3]["name"], "read_file");
    assert_eq!(frames[3]["path"], "~/work.txt");
    assert_eq!(frames[5]["op"], "finish");
}
