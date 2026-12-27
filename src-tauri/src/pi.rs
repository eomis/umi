//! Embedded Pi worker. The desktop process keeps the model transport and all
//! write authority. Each isolated worker is scoped to one bounded run.
use rquickjs::{Context, Function, Promise, Runtime};
use serde::Deserialize;
use serde_json::json;
use std::{
    cell::Cell,
    io::{self, BufRead, Write},
    rc::Rc,
    time::{Duration, Instant},
};
const FAILED: &str = "Pi 运行中断，已保留原文。请检查应用版本后重试。";
const FLAG: &str = "--umi-pi-worker";
const MAX: usize = 8 * 1024 * 1024;
type Outcome<T> = Result<T, String>;

struct Machine {
    ctx: Context,
    start: Rc<Cell<Instant>>,
}
impl Machine {
    fn new() -> Outcome<Self> {
        let rt = Runtime::new().map_err(|_| FAILED)?;
        rt.set_memory_limit(48 * 1024 * 1024);
        rt.set_max_stack_size(512 * 1024);
        let start = Rc::new(Cell::new(Instant::now()));
        let clock = start.clone();
        rt.set_interrupt_handler(Some(Box::new(move || {
            clock.get().elapsed() > Duration::from_secs(3)
        })));
        let ctx = Context::full(&rt).map_err(|_| FAILED)?;
        ctx.with(|c| c.eval::<(), _>(include_str!(concat!(env!("OUT_DIR"), "/pi.js"))))
            .map_err(|_| FAILED)?;
        Ok(Self { ctx, start })
    }
    fn step(&self, input: &str) -> Outcome<String> {
        self.start.set(Instant::now());
        self.ctx
            .with(|ctx| -> rquickjs::Result<String> {
                let step: Function = ctx.globals().get("step")?;
                let pending: Promise = step.call((input,))?;
                pending.finish()
            })
            .map_err(|_| FAILED.into())
    }
}
pub fn worker_mode() -> bool {
    if std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new(FLAG)) {
        return false;
    }
    if serve().is_err() {
        std::process::exit(2)
    }
    true
}
fn serve() -> Outcome<()> {
    use std::io::Read;
    let machine = Machine::new()?;
    let mut reader = io::stdin().lock();
    let mut writer = io::stdout().lock();
    for _ in 0..4 {
        let mut msg = String::new();
        reader
            .by_ref()
            .take(MAX as u64 + 1)
            .read_line(&mut msg)
            .map_err(|_| FAILED)?;
        if msg.is_empty() {
            break;
        }
        if !msg.ends_with('\n') || msg.len() > MAX {
            return Err(FAILED.into());
        }
        let response = machine.step(msg.trim_end())?;
        writeln!(writer, "{response}")
            .and_then(|_| writer.flush())
            .map_err(|_| FAILED)?;
        if response == r#"{"op":"finish"}"# {
            break;
        }
    }
    Ok(())
}

#[cfg(not(test))]
mod ipc {
    use super::*;
    use std::process::{Child, ChildStdout, Command, Stdio};
    pub(super) struct Worker {
        child: Child,
        reader: io::BufReader<ChildStdout>,
    }
    impl Worker {
        pub fn new() -> Outcome<Self> {
            let mut cmd = Command::new(std::env::current_exe().map_err(|_| FAILED)?);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x08000000);
            }
            cmd.arg(FLAG)
                .env_clear()
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            #[cfg(windows)]
            if let Some(root) = std::env::var_os("SystemRoot") {
                cmd.env("SystemRoot", root);
            }
            let mut child = cmd.spawn().map_err(|_| FAILED)?;
            let reader = io::BufReader::new(child.stdout.take().ok_or(FAILED)?);
            Ok(Self { child, reader })
        }
        pub fn step(&mut self, message: &str) -> Outcome<String> {
            use std::io::Read;
            if message.len() >= MAX || message.contains('\n') {
                return Err(FAILED.into());
            }
            let out = self.child.stdin.as_mut().ok_or(FAILED)?;
            writeln!(out, "{message}")
                .and_then(|_| out.flush())
                .map_err(|_| FAILED)?;
            let mut response = String::new();
            self.reader
                .by_ref()
                .take(1024)
                .read_line(&mut response)
                .map_err(|_| FAILED)?;
            if !response.ends_with('\n') {
                return Err(FAILED.into());
            }
            Ok(response)
        }
    }
    impl Drop for Worker {
        fn drop(&mut self) {
            self.child.stdin.take();
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Event {
    Infer,
    ReadTask { task: i64 },
    Finish,
}
pub fn run(
    input: &str,
    worker: bool,
    mut infer: impl FnMut(Option<&serde_json::Value>) -> Outcome<String>,
    inspect: impl FnOnce(i64) -> Outcome<serde_json::Value>,
) -> Outcome<String> {
    #[cfg(test)]
    let runner = Machine::new()?;
    #[cfg(not(test))]
    let mut runner = ipc::Worker::new()?;
    let mut frame = json!({"text":input,"worker":worker}).to_string();
    let mut result = None;
    let mut detail = None;
    let mut inspect = Some(inspect);
    for _ in 0..4 {
        let event = serde_json::from_str(&runner.step(&frame)?).map_err(|_| FAILED)?;
        match event {
            Event::Infer if result.is_none() => {
                let raw = infer(detail.as_ref())?;
                let value: serde_json::Value =
                    serde_json::from_str(&raw).map_err(|_| "模型未返回有效结论，已保留原文。")?;
                if value["action"] == "inspect" && (worker || detail.is_some()) {
                    return Err("已达到本轮查阅上限。".into());
                }
                frame = value.to_string();
                result = Some(raw);
            }
            Event::ReadTask { task } if !worker && detail.is_none() && task > 0 => {
                if result.take().as_deref().and_then(crate::db::inspect_target) != Some(task) {
                    return Err(FAILED.into());
                }
                let item = inspect.take().ok_or(FAILED)?(task)?;
                frame = item.to_string();
                detail = Some(item);
            }
            Event::Finish => {
                let raw = result.ok_or(FAILED)?;
                if crate::db::inspect_target(&raw).is_some() {
                    return Err(FAILED.into());
                }
                return Ok(raw);
            }
            _ => return Err(FAILED.into()),
        }
    }
    Err(FAILED.into())
}
