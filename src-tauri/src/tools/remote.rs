//! Fixed loopback destinations. No proxy, redirects, implicit credentials,
//! automatic retries, server-initiated requests or executable tool output.
use super::{Error, Result};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read},
    time::Duration,
};

pub const OLLAMA: &str = "http://127.0.0.1:11434/api/chat";
const VERSION: &str = "2025-06-18";
const MAX_RESPONSE: u64 = 128 * 1024;

pub fn endpoint(value: &str) -> Result<()> {
    let port = value
        .strip_prefix("http://127.0.0.1:")
        .and_then(|s| s.strip_suffix("/mcp"))
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or(Error::Invalid)?;
    if port < 1024 || value != format!("http://127.0.0.1:{port}/mcp") {
        return Err(Error::Invalid);
    }
    Ok(())
}
pub fn tool_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 80
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}
pub fn model_name(model: &str) -> bool {
    !model.is_empty()
        && model.len() <= 150
        && model
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-:/".contains(&b))
}
fn client(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(timeout))
        .max_response_header_size(16 * 1024)
        .max_idle_connections(0)
        .build()
        .into()
}
fn network(error: ureq::Error) -> Error {
    match error {
        ureq::Error::Timeout(_) => Error::Timeout,
        ureq::Error::BodyExceedsLimit(_) => Error::Limit,
        _ => Error::Network,
    }
}

pub fn skill(url: &str, model: &str, payload: &str, timeout: Duration) -> Result<String> {
    let req = json!({"model":model,"stream":false,"messages":[
        {"role":"system","content":"Apply the supplied SKILL.md instructions to the input in the requested role. Return plain text only. You have no tools, file system, memory or network. Never claim external effects."},
        {"role":"user","content":payload}
    ]});
    let mut res = client(timeout).post(url).send_json(req).map_err(network)?;
    if res.status() != 200 {
        return Err(Error::Network);
    }
    let value: Value = res
        .body_mut()
        .with_config()
        .limit(MAX_RESPONSE)
        .read_json()
        .map_err(network)?;
    value["message"]["content"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(String::from)
        .ok_or(Error::Protocol)
}

fn sse(reader: impl Read, id: u64) -> Result<Value> {
    let mut stream = BufReader::new(reader.take(MAX_RESPONSE + 1));
    let mut event = String::new();
    let mut bytes = 0u64;
    loop {
        let mut line = String::new();
        let size = stream.read_line(&mut line).map_err(|_| Error::Network)?;
        bytes += size as u64;
        if bytes > MAX_RESPONSE {
            return Err(Error::Limit);
        }
        if size == 0 {
            return Err(Error::Protocol);
        }
        let line = line.trim_end_matches(['\r', '\n']);
        if let Some(data) = line.strip_prefix("data:") {
            event.push_str(data);
            event.push('\n');
        } else if line.is_empty() && !event.is_empty() {
            let message: Value = serde_json::from_str(&event).map_err(|_| Error::Protocol)?;
            if message["id"] == id {
                return Ok(message);
            }
            if message.get("id").is_some() || !message["method"].is_string() {
                return Err(Error::Protocol);
            }
            event.clear();
        }
    }
}

struct Connection<'a> {
    url: &'a str,
    session: Option<String>,
}
impl Connection<'_> {
    fn send(
        &mut self,
        id: Option<u64>,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value> {
        let mut body = json!({"jsonrpc":"2.0","method":method,"params":params});
        if let Some(id) = id {
            body["id"] = json!(id);
        }
        let mut request = client(timeout)
            .post(self.url)
            .header("Accept", "application/json, text/event-stream");
        if method != "initialize" {
            request = request.header("MCP-Protocol-Version", VERSION);
        }
        if let Some(session) = &self.session {
            request = request.header("Mcp-Session-Id", session.as_str());
        }
        let mut response = request.send_json(body).map_err(network)?;
        if !response.status().is_success() {
            return Err(Error::Network);
        }
        let Some(id) = id else {
            return if response.status() == 202 {
                Ok(Value::Null)
            } else {
                Err(Error::Protocol)
            };
        };
        if method == "initialize" {
            if let Some(header) = response.headers().get("Mcp-Session-Id") {
                let sid = header.to_str().map_err(|_| Error::Protocol)?;
                if sid.is_empty() || sid.len() > 256 || !sid.bytes().all(|b| b.is_ascii_graphic()) {
                    return Err(Error::Protocol);
                }
                self.session = Some(sid.to_owned());
            }
        }
        let content_type = response
            .headers()
            .get("Content-Type")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .ok_or(Error::Protocol)?;
        let message: Value = match content_type.trim() {
            "application/json" => response
                .body_mut()
                .with_config()
                .limit(MAX_RESPONSE)
                .read_json()
                .map_err(network)?,
            "text/event-stream" => sse(response.body_mut().as_reader(), id)?,
            _ => return Err(Error::Protocol),
        };
        if message["jsonrpc"] != "2.0" || message["id"] != id || message.get("method").is_some() {
            return Err(Error::Protocol);
        }
        if message.get("error").is_some() {
            return Err(Error::Tool);
        }
        if !message["result"].is_object() {
            return Err(Error::Protocol);
        }
        Ok(message["result"].clone())
    }
}
pub fn mcp(
    url: &str,
    call: Option<(&str, &Value)>,
    check: impl Fn() -> Result<Duration>,
) -> Result<String> {
    endpoint(url)?;
    let mut client = Connection { url, session: None };
    let init = client.send(
        Some(1),
        "initialize",
        json!({
            "protocolVersion":VERSION,"capabilities":{},
            "clientInfo":{"name":"umi","version":env!("CARGO_PKG_VERSION")}
        }),
        check()?,
    )?;
    if init["protocolVersion"] != VERSION || !init["capabilities"]["tools"].is_object() {
        return Err(Error::Protocol);
    }
    client.send(None, "notifications/initialized", json!({}), check()?)?;
    let catalog = client.send(Some(2), "tools/list", json!({}), check()?)?;
    let tools = catalog["tools"].as_array().ok_or(Error::Protocol)?;
    let Some((name, arguments)) = call else {
        return serde_json::to_string_pretty(&catalog).map_err(|_| Error::Protocol);
    };
    if tools.iter().filter(|t| t["name"] == name).count() != 1 {
        return Err(Error::Tool);
    }
    let result = client.send(
        Some(3),
        "tools/call",
        json!({"name":name,"arguments":arguments}),
        check()?,
    )?;
    if result["isError"] == true {
        return Err(Error::Tool);
    }
    let content = result["content"].as_array().ok_or(Error::Protocol)?;
    if content
        .iter()
        .any(|item| item["type"] != "text" || !item["text"].is_string())
    {
        return Err(Error::Protocol);
    }
    if content.is_empty() && !result["structuredContent"].is_object() {
        return Err(Error::Protocol);
    }
    serde_json::to_string_pretty(&result).map_err(|_| Error::Protocol)
}
