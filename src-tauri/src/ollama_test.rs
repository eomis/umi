use super::*;
use std::io::{BufRead, BufReader, Read};
use std::net::TcpListener;
#[test]
fn ollama_uses_bounded_chat_post() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut input = BufReader::new(&mut client);
        let mut line = String::new();
        input.read_line(&mut line).unwrap();
        assert!(line.starts_with("POST /api/chat "));
        let mut size = 0;
        loop {
            line.clear();
            input.read_line(&mut line).unwrap();
            if line.trim().is_empty() {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                size = value.trim().parse::<usize>().unwrap()
            }
        }
        let mut body = vec![0; size];
        input.read_exact(&mut body).unwrap();
        let value: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["model"], "fixture");
        assert_eq!(value["format"]["additionalProperties"], false);
        assert_eq!(value["messages"][0]["role"], "system");
        assert_eq!(value["messages"][1]["content"], r#"{"input":"question"}"#);
        let reply = r#"{"eval_count":7,"prompt_eval_count":11,"message":{"content":"received"}}"#;
        write!(client,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",reply.len(),reply).unwrap();
    });
    let mut usage = Usage::default();
    let result = ollama(
        "fixture",
        &Request::new(&json!({"input":"question"})),
        port,
        &mut usage,
    );
    assert_eq!(json!(usage)["output"], 7);
    server.join().unwrap();
    assert_eq!(result.unwrap(), "received");
}
