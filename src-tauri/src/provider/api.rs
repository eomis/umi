use super::*;
use keyring::Entry;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
fn endpoint(base: &str) -> Result<String, String> {
    let invalid = "请填写 HTTPS 服务地址。本机服务可使用回环 HTTP 地址。";
    let url = url::Url::parse(base.trim()).map_err(|_| invalid)?;
    if (url.scheme() != "https"
        && !(url.scheme() == "http"
            && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.host().is_none()
        || url.as_str().len() > 400
    {
        return Err(invalid.into());
    }
    Ok(url.as_str().trim_end_matches('/').to_string())
}
fn entry(base: &str) -> Result<Entry, String> {
    // Windows Credential Manager compares target names without case sensitivity.
    // Encode the canonical path so /TeamA and /teama never share a credential.
    let account = endpoint(base)?
        .bytes()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    Entry::new(crate::upgrade::credentials(), &account).map_err(|_| "无法访问系统凭据存储。".into())
}
pub fn save_key(base: &str, key: &str) -> Result<(), String> {
    if key.is_empty() || key.len() > 2400 || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("请检查密钥格式。".into());
    }
    entry(base)?
        .set_password(key)
        .map_err(|_| "未能保存到系统凭据存储。".into())
}
pub fn delete_key(base: &str) -> Result<(), String> {
    match entry(base)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        _ => Err("无法删除系统凭据。".into()),
    }
}
fn token(base: &str) -> Result<String, String> {
    match entry(base)?.get_password() {
        Ok(k) => Ok(k),
        Err(keyring::Error::NoEntry) if base.starts_with("http://") => Ok(String::new()),
        _ => Err("请为当前服务地址保存密钥，并允许访问系统凭据。".into()),
    }
}
fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(timeout))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}
pub(super) const TIMEOUT: &str = "请求超时，请检查连接后手动重试。";
fn read(result: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, String> {
    let mut response = result.map_err(service_error)?;
    if !response.status().is_success() {
        return Err("服务响应异常，已停止请求。".into());
    }
    response
        .body_mut()
        .with_config()
        .limit(1024 * 1024)
        .read_json()
        .map_err(|e| {
            match e {
                ureq::Error::Timeout(_) => TIMEOUT,
                _ => "模型服务未返回有效数据。",
            }
            .into()
        })
}
fn service_error(e: ureq::Error) -> &'static str {
    match e {
        ureq::Error::Timeout(_) => TIMEOUT,
        ureq::Error::StatusCode(500..=599) => "服务暂时不可用，请稍后重试。",
        ureq::Error::StatusCode(401 | 403) => "认证失败，请检查密钥或访问权限。",
        ureq::Error::StatusCode(429) => "服务繁忙或额度不足。",
        _ => "无法连接服务，请检查服务地址和模型支持。",
    }
}
pub(super) fn completion(
    base: &str,
    model: &str,
    request: &Request,
    effort: Option<super::Effort>,
    usage: &mut Usage,
) -> Result<String, String> {
    let base = endpoint(base)?;
    let key = token(&base)?;
    complete_at(&base, &key, model, request, effort, usage)
}
fn complete_at(
    base: &str,
    key: &str,
    model: &str,
    request: &Request,
    effort: Option<super::Effort>,
    usage: &mut Usage,
) -> Result<String, String> {
    let chat = request.messages();
    let mut req = agent(DEADLINE).post(format!("{base}/chat/completions"));
    if !key.is_empty() {
        req = req.header("Authorization", format!("Bearer {key}"))
    }
    let mut body = json!({"model":model,"messages":chat,"response_format":{"type":"json_object"},"stream":false});
    if let Some(level) = effort {
        body["reasoning_effort"] = json!(level);
    }
    let data = read(req.send_json(body))?;
    parse_completion(data, usage)
}
fn parse_completion(data: Value, usage: &mut Usage) -> Result<String, String> {
    *usage = Usage::api(&data);
    data["choices"][0]["message"]["content"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| "未收到模型回复。".into())
}
pub(super) fn models(base: Option<&str>) -> Result<Vec<String>, String> {
    let client = agent(Duration::from_secs(10));
    let (request, list, key) = if let Some(base) = base {
        let base = endpoint(base)?;
        let key = token(&base)?;
        let mut req = client.get(format!("{base}/models"));
        if !key.is_empty() {
            req = req.header("Authorization", format!("Bearer {key}"))
        }
        (req, "data", "id")
    } else {
        (
            client.get("http://127.0.0.1:11434/api/tags"),
            "models",
            "name",
        )
    };
    let response = read(request.call())?;
    Ok(response[list]
        .as_array()
        .ok_or("模型列表格式无效。")?
        .iter()
        .filter_map(|item| model_name(item[key].as_str()?).ok().map(String::from))
        .take(500)
        .collect())
}
#[test]
fn credential_scope() {
    for bad in [
        "http://remote.test",
        "https://a:b@remote.test",
        "https://remote.test?key=x",
        "file:///tmp",
        "https://a#frag",
    ] {
        assert!(endpoint(bad).is_err());
    }
    assert_eq!(
        endpoint("https://TEST.test/v1/").unwrap(),
        "https://test.test/v1"
    );
    assert_ne!(endpoint("https://a/v1"), endpoint("https://a/v2"));
    assert!(endpoint("http://127.0.0.1:11435/v1").is_ok());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read},
        net::TcpListener,
    };
    #[test]
    fn failure_then_recovery_without_replaying_input() {
        for (status, expected) in [(403, "auth"), (429, "limit"), (503, "service")] {
            let message = read(Err(ureq::Error::StatusCode(status))).unwrap_err();
            assert_eq!(crate::provider::diagnostics::issue(&message), expected);
        }
        let offline = read(Err(ureq::Error::ConnectionFailed)).unwrap_err();
        assert_eq!(crate::provider::diagnostics::issue(&offline), "offline");
        let mut usage = Usage::default();
        let data = json!({"usage":{"prompt_tokens":12,"completion_tokens":0},"choices":[]});
        assert!(parse_completion(data, &mut usage).is_err());
        assert_eq!(json!(usage)["input"], 12);
        assert_eq!(json!(usage)["output"], 0);
        let reply = json!({"choices":[{"message":{"content":"ok"}}]});
        assert_eq!(parse_completion(reply, &mut usage).unwrap(), "ok");
        assert_eq!(usage, Usage::default());
    }
    #[test]
    fn full_api_path_without_a_cli_or_real_password() {
        use crate::db::{Action, Input, Store};
        keyring::set_default_credential_builder(keyring::mock::default_credential_builder());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/v1", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut client, _) = listener.accept().unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&mut client);
            let mut headers = String::new();
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line.trim().is_empty() {
                    break;
                }
                headers.push_str(&line);
            }
            let headers = headers.to_lowercase();
            assert!(headers.starts_with("post /v1/chat/completions "));
            assert!(!headers.contains("authorization:"));
            let n = headers
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .unwrap()
                .trim()
                .parse::<usize>()
                .unwrap();
            let mut buf = vec![0; n];
            reader.read_exact(&mut buf).unwrap();
            let data: Value = serde_json::from_slice(&buf).unwrap();
            assert_eq!(data["response_format"]["type"], "json_object");
            assert!(data["messages"][1]["content"]
                .as_str()
                .unwrap()
                .contains("安排复盘"));
            let result=json!({"action":"create","title":"复盘","task":0,"description":"","reply":"","memory":""}).to_string();
            let response = json!({"choices":[{"message":{"content":result}}]}).to_string();
            write!(client,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",response.len(),response).unwrap();
        });
        let store = Store::open(std::path::Path::new(":memory:")).unwrap();
        let id = store
            .apply(Action::Note {
                body: "安排复盘".into(),
                task: None,
            })
            .unwrap();
        crate::harness::run(
            &store,
            Input::Chat(id),
            Provider::OpenAI {
                effort: None,
                base,
                model: "local-fixture".into(),
            },
            vec![],
            answer,
        )
        .unwrap();
        server.join().unwrap();
        let w = store.read().unwrap();
        assert_eq!(w.tasks[0].title, "复盘");
        assert!(w.messages[1].receipt.is_some());
    }
    #[test]
    fn compatible_service_receives_structured_request() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/v1", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut client, _) = listener.accept().unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&mut client);
            let mut headers = String::new();
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line.trim().is_empty() {
                    break;
                }
                headers.push_str(&line);
            }
            let headers = headers.to_lowercase();
            assert!(headers.starts_with("post /v1/chat/completions "));
            assert!(headers.contains("authorization: bearer fixture"));
            let n = headers
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .unwrap()
                .trim()
                .parse::<usize>()
                .unwrap();
            let mut buf = vec![0; n];
            reader.read_exact(&mut buf).unwrap();
            let data: Value = serde_json::from_slice(&buf).unwrap();
            assert_eq!(data["response_format"]["type"], "json_object");
            assert_eq!(data["reasoning_effort"], "high");
            assert_eq!(data["messages"][1]["content"], r#"{"input":"test"}"#);
            let response = json!({"usage":{"prompt_tokens":3,"completion_tokens":5},"choices":[{"message":{"content":"received"}}]}).to_string();
            write!(client,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",response.len(),response).unwrap();
        });
        let mut usage = Usage::default();
        let response = complete_at(
            &base,
            "fixture",
            "llm",
            &Request::new(&json!({"input":"test"})),
            Some(crate::provider::Effort::High),
            &mut usage,
        );
        server.join().unwrap();
        assert_eq!(response.unwrap(), "received");
        assert_eq!(json!(usage)["input"], 3);
        assert_eq!(json!(usage)["output"], 5);
    }
}
