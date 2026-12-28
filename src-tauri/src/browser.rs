// Explicit user action from the preview toolbar. No arbitrary URI schemes,
// credentials, local hosts, protocol handlers supplied by the page or shell evaluation.
fn web_url(raw: &str) -> Result<url::Url, ()> {
    if raw.len() > 4096 || !raw.starts_with("https://") || raw.contains(['\\', '\r', '\n', '\t']) {
        return Err(());
    }
    let page = url::Url::parse(raw).map_err(|_| ())?;
    let domain = page.domain().ok_or(())?;
    let (_, suffix) = domain.rsplit_once('.').ok_or(())?;
    if !page.username().is_empty()
        || page.password().is_some()
        || page.port().is_some()
        || !domain
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == b'.' || ch == b'-')
        || !suffix.bytes().all(|ch| ch.is_ascii_alphabetic())
        || suffix.len() < 2
        || matches!(suffix, "localhost" | "local" | "internal" | "lan")
    {
        return Err(());
    }
    Ok(page)
}

#[tauri::command]
pub async fn open_web(url: String) -> Result<(), ()> {
    let page = web_url(&url)?;
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "macos")]
        let application = "/usr/bin/open";
        #[cfg(windows)]
        let application = std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or(())?)
            .join("explorer.exe");
        #[cfg(not(any(windows, target_os = "macos")))]
        let application = "/usr/bin/xdg-open";
        // Explorer may return a nonzero status after activating an existing browser.
        let status = std::process::Command::new(application)
            .arg(page.as_str())
            .status()
            .map_err(|_| ())?;
        if cfg!(windows) || status.success() {
            Ok(())
        } else {
            Err(())
        }
    })
    .await
    .map_err(|_| ())?
}

#[test]
fn only_https_pages_can_leave_the_viewer() {
    assert!(web_url("https://example.com/doc?a=b#section").is_ok());
    for raw in [
        "file:///tmp/s",
        "http://example.org",
        "https://user@foo.org/",
        "https://example.org:8080",
        "https://tauri.localhost/",
        "https://127.0.0.1/",
        "https://[::1]/",
        "https://ipc.localhost/",
    ] {
        assert!(web_url(raw).is_err());
    }
}
