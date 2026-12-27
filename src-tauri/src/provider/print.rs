//! Optional print-mode adapter. No session continuation, permission bypass or shell.
use super::*;
use std::io::Read;
use std::thread;

pub(super) fn run(
    path: &Path,
    args: &[&str],
    input: String,
    limit: Duration,
) -> Result<String, String> {
    let tmp = tempfile::tempdir().map_err(|_| "无法创建临时目录。")?;
    let mut cmd = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    // The npm executable may use env node. Finder starts with a short PATH.
    if let Some(dir) = path.parent() {
        let inherited = env::var_os("PATH").unwrap_or_default();
        let dirs = std::iter::once(dir.to_owned())
            .chain(env::split_paths(&inherited).filter(|p| p.is_absolute()));
        if let Ok(paths) = env::join_paths(dirs) {
            cmd.env("PATH", paths);
        }
    }
    let mut child = cmd
        .args(args)
        .current_dir(tmp.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "无法启动本机 CLI。")?;
    let mut stdin = child.stdin.take().expect("piped input");
    let stdout = child.stdout.take().expect("piped output");
    let mut stderr = child.stderr.take().expect("piped errors");
    let (err_tx, err_rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr.by_ref().take(32768).read_to_end(&mut buf);
        let _ = std::io::copy(&mut stderr, &mut std::io::sink());
        let _ = err_tx.send(diagnostic(&String::from_utf8_lossy(&buf)));
    });
    let writer = thread::spawn(move || stdin.write_all(input.as_bytes()));
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut text = String::new();
        let res = stdout
            .take(1_048_577)
            .read_to_string(&mut text)
            .map(|_| text);
        let _ = tx.send(res);
    });
    let start = Instant::now();
    let success = loop {
        match child.try_wait() {
            Ok(Some(code)) => break code.success(),
            Ok(None) if start.elapsed() < limit => thread::sleep(Duration::from_millis(60)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("本机 CLI 未按时完成，输入已保留。".into());
            }
        }
    };
    let output = rx
        .recv_timeout(Duration::from_secs(2))
        .map_err(|_| "没有收到输出。")?
        .map_err(|_| "无法读取输出。")?;
    if !success || output.trim().is_empty() {
        return Err(err_rx
            .recv_timeout(Duration::from_secs(1))
            .unwrap_or("没有收到本机 CLI 的回复。")
            .into());
    }
    if output.len() > 1_048_576 || !matches!(writer.join(), Ok(Ok(()))) {
        return Err("本机 CLI 输入输出异常。".into());
    }
    Ok(output)
}

// Never forward stderr; a CLI may include credentials or the user's request there.
fn diagnostic(s: &str) -> &'static str {
    if s.contains("额度已用尽") || s.contains("无可用 Token 额度") {
        "当前模型额度已用尽，请切换模型或等待额度恢复。"
    } else if s.contains("429") {
        "服务暂时限流，请稍后重试。"
    } else if s.contains("401") || s.contains("未登录") {
        "本机 CLI 尚未登录，请先完成登录。"
    } else {
        "请检查本机 CLI 登录、模型和版本。"
    }
}
#[test]
fn no_raw_errors() {
    assert!(diagnostic("429 额度已用尽 SECRET").contains("额度已用尽"));
    assert!(!diagnostic("SECRET").contains("SECRET"));
}
