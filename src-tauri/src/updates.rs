//! GitHub is the distribution trust boundary. Never launch downloaded code.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::Path,
    time::Duration,
};
use tauri::Manager;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

const API: &str = "https://api.github.com/repos/eomis/umi";
const MAX_FILE: u64 = 512 * 1024 * 1024;
const INVALID: &str = "updateInvalid";
const NETWORK: &str = "updateNetwork";
const STORAGE: &str = "updateStorage";
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    size: u64,
    digest: String,
    browser_download_url: String,
}
#[derive(Deserialize)]
struct Object {
    #[serde(rename = "type")]
    kind: String,
    sha: String,
}
#[derive(Deserialize)]
struct Reference {
    object: Object,
}
#[derive(Deserialize)]
struct Tag {
    tag: String,
    object: Object,
    message: String,
}
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    version: String,
    name: String,
    sha256: String,
    size: u64,
    signing: &'static str,
}

fn version(s: &str) -> Result<[u16; 3]> {
    let mut fields = s.split('.');
    let mut parts = [0; 3];
    for part in &mut parts {
        let raw = fields.next().ok_or(INVALID)?;
        *part = raw.parse().map_err(|_| INVALID)?;
        if part.to_string() != raw {
            return Err(INVALID);
        }
    }
    if fields.next().is_some() {
        return Err(INVALID);
    }
    Ok(parts)
}

fn encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex(s: &str, length: usize) -> bool {
    s.len() == length
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn asset_url(tag: &str, name: &str) -> String {
    format!("https://github.com/eomis/umi/releases/download/{tag}/{name}")
}

impl Release {
    fn newer(&self, installed: &str) -> Result<bool> {
        if self.draft || self.prerelease {
            return Err(INVALID);
        }
        Ok(version(self.tag_name.strip_prefix('v').ok_or(INVALID)?)? > version(installed)?)
    }

    fn asset(&self, name: &str) -> Result<(&Asset, &str)> {
        let asset = self.assets.iter().find(|a| a.name == name).ok_or(INVALID)?;
        let hash = asset.digest.strip_prefix("sha256:").ok_or(INVALID)?;
        if asset.state != "uploaded"
            || !(1..=MAX_FILE).contains(&asset.size)
            || asset.browser_download_url != asset_url(&self.tag_name, name)
            || !hex(hash, 64)
        {
            return Err(INVALID);
        }
        Ok((asset, hash))
    }

    fn verify(&self, tag: Tag, platform: (&str, &str)) -> Result<Update> {
        let v = self.tag_name.strip_prefix('v').ok_or(INVALID)?;
        if self.assets.len() != 4
            || tag.tag != self.tag_name
            || tag.object.kind != "commit"
            || !hex(&tag.object.sha, 40)
        {
            return Err(INVALID);
        }
        let names = [
            format!("UMI-{v}-macos-arm64.zip"),
            format!("UMI-{v}-macos-x86_64.zip"),
            format!("UMI-{v}-windows-x86_64-setup.exe"),
        ];
        let mut sums = String::new();
        for name in &names {
            sums.push_str(&format!("{}  {name}\n", self.asset(name)?.1));
        }
        let (manifest, digest) = self.asset("SHA256SUMS.txt")?;
        if digest != encode(&Sha256::digest(sums.as_bytes())) || manifest.size != sums.len() as u64
        {
            return Err(INVALID);
        }
        // Require the canonical annotated tag and all three hashes, never trust release prose.
        let windows = ["unsigned", "authenticode"]
            .into_iter()
            .find(|status| {
                tag.message.trim_end_matches('\n')
                    == format!(
                        "UMI v{v}\n\nmacOS: notarized\nWindows: {status}\n\n{}",
                        sums.trim_end()
                    )
            })
            .ok_or(INVALID)?;
        let (index, signing) = match platform {
            ("macos", "aarch64") => (0, "notarized"),
            ("macos", "x86_64") => (1, "notarized"),
            ("windows", "x86_64") => (2, windows),
            _ => return Err("updateUnsupported"),
        };
        let (file, hash) = self.asset(&names[index])?;
        Ok(Update {
            version: v.to_owned(),
            name: file.name.clone(),
            sha256: hash.to_owned(),
            size: file.size,
            signing,
        })
    }
}

fn get(url: &str, timeout: u64) -> Result<ureq::http::Response<ureq::Body>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .https_only(true)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(timeout)))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    agent
        .get(url)
        .header("User-Agent", "UMI-Desktop")
        .call()
        .map_err(|_| NETWORK)
}

fn metadata<T: serde::de::DeserializeOwned>(path: &str) -> Result<T> {
    let mut response = get(&format!("{API}/{path}"), 10)?;
    if response.status() != 200 {
        return Err(INVALID);
    }
    response
        .body_mut()
        .with_config()
        .limit(256 * 1024)
        .read_json()
        .map_err(|_| INVALID)
}

fn latest() -> Result<Option<Update>> {
    let release: Release = metadata("releases/latest")?;
    if !release.newer(env!("CARGO_PKG_VERSION"))? {
        return Ok(None);
    }
    let reference: Reference = metadata(&format!("git/ref/tags/{}", release.tag_name))?;
    if reference.object.kind != "tag" || !hex(&reference.object.sha, 40) {
        return Err(INVALID);
    }
    let tag: Tag = metadata(&format!("git/tags/{}", reference.object.sha))?;
    release
        .verify(tag, (std::env::consts::OS, std::env::consts::ARCH))
        .map(Some)
}

fn redirect(raw: &str) -> Result<url::Url> {
    let u = url::Url::parse(raw).map_err(|_| INVALID)?;
    if u.scheme() != "https"
        || u.host_str() != Some("release-assets.githubusercontent.com")
        || !u.username().is_empty()
        || u.password().is_some()
        || u.port().is_some()
        || u.fragment().is_some()
    {
        return Err(INVALID);
    }
    Ok(u)
}

fn download(update: &Update, folder: &Path) -> Result<String> {
    let mut response = get(
        &asset_url(&format!("v{}", update.version), &update.name),
        180,
    )?;
    if response.status() == 302 {
        let location = response
            .headers()
            .get("location")
            .and_then(|h| h.to_str().ok())
            .ok_or(INVALID)?;
        response = get(redirect(location)?.as_str(), 180)?;
    }
    if response.status() != 200 {
        return Err(INVALID);
    }
    save(
        response.into_body().into_reader(),
        update,
        folder,
        quarantine,
    )
}

fn save(
    input: impl Read,
    update: &Update,
    folder: &Path,
    mark: impl FnOnce(&Path) -> Result<()>,
) -> Result<String> {
    let target = folder.join(&update.name);
    if target.try_exists().map_err(|_| STORAGE)? {
        return Err("updateExists");
    }
    let mut staging = tempfile::NamedTempFile::new_in(folder).map_err(|_| STORAGE)?;
    let mut hash = Sha256::new();
    let mut count = 0;
    let mut buf = [0; 64 * 1024];
    let mut body = input.take(update.size + 1);
    loop {
        let n = body.read(&mut buf).map_err(|_| NETWORK)?;
        if n == 0 {
            break;
        }
        count += n as u64;
        hash.update(&buf[..n]);
        staging.write_all(&buf[..n]).map_err(|_| STORAGE)?;
    }
    if count != update.size || encode(&hash.finalize()) != update.sha256 {
        return Err(INVALID);
    }
    staging.as_file().sync_all().map_err(|_| STORAGE)?;
    mark(staging.path())?;
    staging.persist_noclobber(&target).map_err(|_| STORAGE)?;
    Ok(target.to_string_lossy().into_owned())
}

// Preserve platform download safeguards even though the browser was not involved.
fn quarantine(path: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| STORAGE)?
            .as_secs();
        if !std::process::Command::new("/usr/bin/xattr")
            .args(["-w", "com.apple.quarantine", &format!("0081;{now:x};UMI;")])
            .arg(path)
            .output()
            .map_err(|_| STORAGE)?
            .status
            .success()
        {
            return Err(STORAGE);
        }
    }
    #[cfg(target_os = "windows")]
    {
        let mut zone = path.as_os_str().to_owned();
        zone.push(":Zone.Identifier");
        std::fs::write(zone, b"[ZoneTransfer]\r\nZoneId=3\r\n").map_err(|_| STORAGE)?;
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let _ = path;
    Ok(())
}

#[tauri::command]
pub async fn check_update() -> Result<Option<Update>> {
    tauri::async_runtime::spawn_blocking(latest)
        .await
        .map_err(|_| NETWORK)?
}

#[tauri::command]
pub async fn download_update(
    app: tauri::AppHandle,
    version: String,
    sha256: String,
) -> Result<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let update = latest()?.ok_or(INVALID)?;
        if update.version != version || update.sha256 != sha256 {
            return Err(INVALID);
        }
        download(&update, &app.path().download_dir().map_err(|_| STORAGE)?)
    })
    .await
    .map_err(|_| NETWORK)?
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Release, Tag) {
        let asset = |name: String, bytes: &[u8]| Asset {
            browser_download_url: asset_url("v1.10.0", &name),
            name,
            state: "uploaded".into(),
            size: bytes.len() as u64,
            digest: format!("sha256:{}", encode(&Sha256::digest(bytes))),
        };
        let mut assets: Vec<_> = [
            "macos-arm64.zip",
            "macos-x86_64.zip",
            "windows-x86_64-setup.exe",
        ]
        .into_iter()
        .map(|suffix| asset(format!("UMI-1.10.0-{suffix}"), b"synthetic"))
        .collect();
        let sums = assets
            .iter()
            .map(|a| format!("{}  {}\n", &a.digest[7..], a.name))
            .collect::<String>();
        assets.push(asset("SHA256SUMS.txt".into(), sums.as_bytes()));
        (
            Release {
                tag_name: "v1.10.0".into(),
                draft: false,
                prerelease: false,
                assets,
            },
            Tag {
                tag: "v1.10.0".into(),
                object: Object {
                    kind: "commit".into(),
                    sha: "a".repeat(40),
                },
                message: format!("UMI v1.10.0\n\nmacOS: notarized\nWindows: unsigned\n\n{sums}"),
            },
        )
    }

    #[test]
    fn stable_versions_only() {
        let (mut r, _) = fixture();
        assert!(r.newer("1.9.9").unwrap());
        assert!(!r.newer("1.10.0").unwrap());
        assert!(!r.newer("2.0.0").unwrap());
        for bad in [
            "+1.2.3",
            "1.2.3-rc1",
            "01.0.0",
            "1.1",
            "1.1.1.1",
            "1.1.65536",
            "1.2.3/other",
        ] {
            assert!(version(bad).is_err());
        }
        r.prerelease = true;
        assert!(r.newer("0.1.0").is_err());
        r.prerelease = false;
        r.draft = true;
        assert!(r.newer("0.1.0").is_err());
    }

    #[test]
    fn require_exact_assets_and_notarization() {
        let mac = ("macos", "aarch64");
        let win = ("windows", "x86_64");
        let (r, t) = fixture();
        assert!(r.verify(t, mac).unwrap().name.ends_with("-arm64.zip"));
        let (r, t) = fixture();
        assert_eq!(r.verify(t, win).unwrap().signing, "unsigned");
        let (r, mut t) = fixture();
        t.message = t.message.replace("unsigned", "authenticode");
        assert_eq!(r.verify(t, win).unwrap().signing, "authenticode");
        let (r, mut t) = fixture();
        t.message = t.message.replace("notarized", "sign-only");
        assert_eq!(r.verify(t, mac), Err(INVALID));
        let (r, mut t) = fixture();
        t.message = t.message.replace("UMI-1.10", "UMI-0.10");
        assert_eq!(r.verify(t, mac), Err(INVALID));
        let (mut r, t) = fixture();
        r.assets[3].digest = format!("sha256:{}", "a".repeat(64));
        assert_eq!(r.verify(t, mac), Err(INVALID));
        let (mut r, t) = fixture();
        r.assets[1].browser_download_url.push_str("?redirect");
        assert_eq!(r.verify(t, mac), Err(INVALID));
        let (mut r, t) = fixture();
        r.assets[0].size = MAX_FILE + 1;
        assert_eq!(r.verify(t, mac), Err(INVALID));
        let (mut r, t) = fixture();
        r.assets.pop();
        assert_eq!(r.verify(t, mac), Err(INVALID));
    }

    #[test]
    fn restrict_redirects() {
        assert!(redirect("https://release-assets.githubusercontent.com/abc?x=y").is_ok());
        for url in [
            "http://release-assets.githubusercontent.com/",
            "https://release-assets.githubusercontent.com.invalid/",
            "https://release-assets.githubusercontent.com@localhost/",
            "https://release-assets.githubusercontent.com:8080/",
            "file:///tmp/a",
        ] {
            assert!(redirect(url).is_err());
        }
    }

    #[test]
    fn atomic_save_rejects_tampering_and_preserves_files() {
        let (r, t) = fixture();
        let u = r.verify(t, ("macos", "x86_64")).unwrap();
        let dir = tempfile::tempdir().unwrap();
        for bad in ["syntheti", "synthetic!", "synthetiX"] {
            assert_eq!(
                save(bad.as_bytes(), &u, dir.path(), |_| panic!()),
                Err(INVALID)
            );
        }
        assert_eq!(
            save("synthetic".as_bytes(), &u, dir.path(), |_| Err(STORAGE)),
            Err(STORAGE)
        );
        assert_eq!(dir.path().read_dir().unwrap().count(), 0);
        let path = save("synthetic".as_bytes(), &u, dir.path(), |_| Ok(())).unwrap();
        assert_eq!(
            save("changed".as_bytes(), &u, dir.path(), |_| Ok(())),
            Err("updateExists")
        );
        assert_eq!(std::fs::read(path).unwrap(), b"synthetic");
    }
}
