//! Keeps dlazy up to date. The site says which version is current and where its installer is
//! (`/api/desktop/release`). This module downloads that installer, checks it against the
//! published size and SHA-256, and swaps it in for the running copy.
use crate::{message, notify, Desktop, Reply};
use anyhow::{anyhow, bail, Context, Result};
use reqwest::Method;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

/// A page event with the latest [`Status`], sent whenever the background check has news.
pub const FOUND: &str = "dlazy:update";
/// A page event with the bytes received so far.
pub const PROGRESS: &str = "dlazy:update-progress";
/// Passed to the copy that starts after an unattended update, so that it stays in the tray.
pub const BACKGROUND: &str = "--background";

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const FIRST_CHECK: Duration = Duration::from_secs(10);
const INTERVAL: Duration = Duration::from_secs(30 * 60);
/// A download that sends nothing for this long is given up.
const STALL: Duration = Duration::from_secs(45);
/// No installer is anywhere near this size.
const MAX_SIZE: u64 = 1024 * 1024 * 1024;
const ATTEMPT_FILE: &str = "update-attempt.json";
/// What an update leaves next to the installed copy while it is being swapped in.
#[cfg(unix)]
const STAGE_PREFIX: &str = ".dlazy-update-";

/// One download or installation at a time.
static BUSY: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Clone, Debug, Deserialize)]
struct Build {
    id: String,
    name: String,
    url: String,
    #[serde(default)]
    mirror: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    sha256: String,
}

impl Build {
    /// Only an installer that can be checked after the download is used.
    fn usable(&self) -> bool {
        let plain = !self.name.is_empty()
            && self.name.len() <= 120
            && !self.name.starts_with('.')
            && !self.name.contains("..")
            && self
                .name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
        plain
            && (1..=MAX_SIZE).contains(&self.size)
            && self.sha256.len() == 64
            && self.sha256.bytes().all(|b| b.is_ascii_hexdigit())
    }
}

#[derive(Debug, Deserialize)]
struct Manifest {
    version: Option<String>,
    #[serde(default)]
    builds: Vec<Build>,
}

/// How this copy was installed, which decides the installer it takes and how it is replaced.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code)]
enum Package {
    Mac,
    Nsis,
    Msi,
    AppImage,
}

impl Package {
    fn build(self) -> &'static str {
        match self {
            Self::Mac => "mac",
            Self::Nsis => "windows",
            Self::Msi => "windows-msi",
            Self::AppImage => "linux-appimage",
        }
    }

    /// Windows asks for permission before an MSI is installed, so someone has to be there.
    fn unattended(self) -> bool {
        self != Self::Msi
    }
}

const MANUAL: &str = "这份安装无法自行更新，请从下载页下载新版本";

#[cfg(target_os = "macos")]
fn bundle() -> Result<PathBuf> {
    // …/dlazy.app/Contents/MacOS/dlazy
    let exe = std::env::current_exe()?;
    let bundle = exe
        .ancestors()
        .nth(3)
        .filter(|path| path.extension().is_some_and(|ext| ext == "app"))
        .context(MANUAL)?;
    let shown = bundle.to_string_lossy();
    // Opened straight from the disk image or the downloads folder, macOS runs a read-only copy.
    if shown.contains("/AppTranslocation/") || shown.starts_with("/Volumes/") {
        bail!("请先把 dlazy 拖到“应用程序”文件夹，再从那里打开");
    }
    Ok(bundle.to_path_buf())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn appimage() -> Result<PathBuf> {
    // Set by the AppImage runtime. A package installed by the system is updated by the system.
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_file())
        .context(MANUAL)
}

fn package() -> Result<Package> {
    #[cfg(target_os = "macos")]
    return bundle().map(|_| Package::Mac);
    #[cfg(windows)]
    return match tauri::utils::platform::bundle_type() {
        Some(tauri::utils::config::BundleType::Nsis) => Ok(Package::Nsis),
        Some(tauri::utils::config::BundleType::Msi) => Ok(Package::Msi),
        _ => Err(anyhow!(MANUAL)),
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    return appimage().map(|_| Package::AppImage);
}

/// `1.2.3`, optionally with a leading `v` and a pre-release suffix.
fn parts(version: &str) -> Option<Vec<u64>> {
    let plain = version.len() <= 32
        && version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'));
    let core = version.trim_start_matches('v').split(['-', '+']).next()?;
    let parts: Vec<u64> = core
        .split('.')
        .map(|n| {
            (!n.is_empty() && n.len() <= 9 && n.bytes().all(|b| b.is_ascii_digit()))
                .then(|| n.parse().ok())
                .flatten()
        })
        .collect::<Option<_>>()?;
    (plain && parts.len() == 3).then_some(parts)
}

fn newer(latest: &str, current: &str) -> bool {
    match (parts(latest), parts(current)) {
        // A release replaces its own pre-release.
        (Some(a), Some(b)) => a > b || (a == b && current.contains('-') && !latest.contains('-')),
        _ => false,
    }
}

/// A version newer than this one, and the installer for this copy when there is one.
struct Offer {
    version: String,
    build: Option<Build>,
}

fn offer(manifest: Manifest, current: &str, package: Option<Package>) -> Option<Offer> {
    let version = manifest.version.filter(|latest| newer(latest, current))?;
    let build = package.and_then(|package| {
        manifest
            .builds
            .into_iter()
            .find(|build| build.id == package.build() && build.usable())
    });
    Some(Offer { version, build })
}

async fn lookup(desktop: &Desktop) -> Reply<Manifest> {
    let body = desktop
        .request(Method::GET, "/api/desktop/release", None, false)
        .await?;
    serde_json::from_value(body).map_err(|_| "无法读取版本信息".to_string())
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    current: &'static str,
    /// Set when a newer version is out.
    latest: Option<String>,
    /// This copy can replace itself. Otherwise the download page has the installer.
    installable: bool,
    size: u64,
    /// The installer is already on this computer.
    ready: bool,
    /// An earlier update to this version did not finish, so it is no longer tried unasked.
    paused: bool,
    reason: Option<String>,
}

fn describe(dir: &Path, offer: Option<&Offer>) -> Status {
    let build = offer.and_then(|offer| offer.build.as_ref());
    let earlier = offer.and_then(|offer| attempt(dir).filter(|a| a.version == offer.version));
    Status {
        current: CURRENT,
        latest: offer.map(|offer| offer.version.clone()),
        installable: build.is_some(),
        size: build.map_or(0, |build| build.size),
        ready: offer.zip(build).is_some_and(|(offer, build)| {
            fs::metadata(cache(dir, &offer.version).join(&build.name))
                .is_ok_and(|meta| meta.is_file() && meta.len() == build.size)
        }),
        paused: earlier.is_some(),
        reason: earlier.and_then(|attempt| attempt.error),
    }
}

/// Asks the site whether a newer version is out.
pub async fn check(desktop: &Desktop) -> Reply<Status> {
    let offer = offer(lookup(desktop).await?, CURRENT, package().ok());
    Ok(describe(&desktop.dir, offer.as_ref()))
}

/// Downloads the newer version when it is not here yet, then restarts into it. This only
/// returns to the page when that could not be done.
pub async fn install(app: &AppHandle) -> Reply<()> {
    let desktop = app.state::<Desktop>();
    let _busy = BUSY.lock().await;
    let package = package().map_err(message)?;
    let offer = offer(lookup(&desktop).await?, CURRENT, Some(package)).ok_or("已是最新版本")?;
    let build = offer.build.as_ref().ok_or(MANUAL)?;
    let file = download(app, &desktop, &offer.version, build)
        .await
        .map_err(message)?;
    swap(app, &desktop, &offer.version, package, file, false)
        .await
        .map_err(message)
}

async fn swap(
    app: &AppHandle,
    desktop: &Desktop,
    version: &str,
    package: Package,
    file: PathBuf,
    quiet: bool,
) -> Result<()> {
    // Never quit halfway through writing a tool's configuration.
    let _op = desktop.operations.lock().await;
    // The helper that finishes the job runs after this copy has quit. If it fails, the next
    // launch finds this note and stops trying on its own.
    record(&desktop.dir, version, None);
    let (handle, dir, expected) = (app.clone(), desktop.dir.clone(), version.to_owned());
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        replace(&handle, &dir, &expected, package, &file, quiet)
    })
    .await
    .map_err(|_| anyhow!("无法安装更新"))
    .and_then(|outcome| outcome);
    if let Err(error) = &outcome {
        record(&desktop.dir, version, Some(format!("{error:#}")));
    }
    outcome
}

// ---- Download ----

fn cache(dir: &Path, version: &str) -> PathBuf {
    dir.join("updates").join(version)
}

/// Installers of versions nobody will install any more.
fn sweep(dir: &Path, keep: impl Fn(&str) -> bool) {
    let Ok(entries) = fs::read_dir(dir.join("updates")) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) && !keep(&name.to_string_lossy()) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Installers come from the site itself or from the project's releases on GitHub.
fn trusted(url: &str, base: &str) -> bool {
    url.strip_prefix(base)
        .is_some_and(|rest| rest.starts_with('/'))
        || url.starts_with("https://github.com/")
}

fn sha256(path: &Path) -> Result<String> {
    let mut hasher = Sha256::new();
    std::io::copy(&mut fs::File::open(path)?, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

fn intact(path: &Path, build: &Build) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() == build.size)
        && sha256(path).is_ok_and(|found| found.eq_ignore_ascii_case(&build.sha256))
}

async fn verified(path: &Path, build: &Build) -> bool {
    let (path, build) = (path.to_owned(), build.clone());
    tauri::async_runtime::spawn_blocking(move || intact(&path, &build))
        .await
        .unwrap_or(false)
}

#[derive(Clone, Serialize)]
struct Progress {
    received: u64,
    total: u64,
}

async fn download(
    app: &AppHandle,
    desktop: &Desktop,
    version: &str,
    build: &Build,
) -> Result<PathBuf> {
    let folder = cache(&desktop.dir, version);
    fs::create_dir_all(&folder).context("无法创建更新目录")?;
    sweep(&desktop.dir, |name| name == version);
    let dest = folder.join(&build.name);
    if verified(&dest, build).await {
        return Ok(dest);
    }
    let http = reqwest::Client::builder()
        .user_agent(format!("dlazy-desktop/{CURRENT}"))
        .connect_timeout(Duration::from_secs(15))
        // GitHub hands the file over through a redirect. Only a local test site is plain http.
        .https_only(desktop.base.starts_with("https://"))
        .build()?;
    let mut failure = anyhow!("没有可用的下载地址");
    for url in [&build.url, &build.mirror] {
        if !trusted(url, &desktop.base) {
            continue;
        }
        match fetch(app, &http, url, &dest, build).await {
            Ok(()) if verified(&dest, build).await => return Ok(dest),
            Ok(()) => {
                let _ = fs::remove_file(&dest);
                failure = anyhow!("安装包校验失败，请稍后重试");
            }
            Err(error) => failure = error,
        }
    }
    Err(failure)
}

async fn fetch(
    app: &AppHandle,
    http: &reqwest::Client,
    url: &str,
    dest: &Path,
    build: &Build,
) -> Result<()> {
    let part = dest.with_extension("part");
    let outcome = stream(app, http, url, &part, build).await;
    match outcome {
        Ok(()) => fs::rename(&part, dest).context("无法保存安装包"),
        Err(error) => {
            let _ = fs::remove_file(&part);
            Err(error)
        }
    }
}

async fn stream(
    app: &AppHandle,
    http: &reqwest::Client,
    url: &str,
    part: &Path,
    build: &Build,
) -> Result<()> {
    const MISMATCH: &str = "安装包与发布信息不一致，请稍后重试";
    let mut response = http
        .get(url)
        .send()
        .await
        .map_err(|_| anyhow!("无法下载更新，请检查网络后重试"))?;
    if !response.status().is_success() {
        bail!("无法下载更新（{}）", response.status().as_u16());
    }
    if response
        .content_length()
        .is_some_and(|length| length != build.size)
    {
        bail!(MISMATCH);
    }
    let mut file = fs::File::create(part).context("无法保存安装包")?;
    let (mut received, mut shown) = (0u64, Instant::now());
    loop {
        let chunk = tokio::time::timeout(STALL, response.chunk())
            .await
            .map_err(|_| anyhow!("下载中断，请检查网络后重试"))?
            .map_err(|_| anyhow!("下载中断，请检查网络后重试"))?;
        let Some(chunk) = chunk else { break };
        received += chunk.len() as u64;
        if received > build.size {
            bail!(MISMATCH);
        }
        file.write_all(&chunk).context("无法保存安装包")?;
        if shown.elapsed() >= Duration::from_millis(120) {
            shown = Instant::now();
            let total = build.size;
            notify(app, PROGRESS, &Progress { received, total });
        }
    }
    file.sync_all().context("无法保存安装包")?;
    if received != build.size {
        bail!(MISMATCH);
    }
    let total = build.size;
    notify(app, PROGRESS, &Progress { received, total });
    Ok(())
}

// ---- A note about the update in progress ----

#[derive(Serialize, Deserialize)]
struct Attempt {
    version: String,
    #[serde(default)]
    error: Option<String>,
}

fn attempt(dir: &Path) -> Option<Attempt> {
    let text = crate::files::read(&dir.join(ATTEMPT_FILE)).ok().flatten()?;
    serde_json::from_str(&text).ok()
}

fn record(dir: &Path, version: &str, error: Option<String>) {
    let note = Attempt {
        version: version.to_owned(),
        error,
    };
    if let Ok(text) = serde_json::to_string(&note) {
        let _ = crate::files::write(&dir.join(ATTEMPT_FILE), Some(&text));
    }
}

/// Run once at launch. An update that got this copy to its version is over, and so are the
/// installers that are no newer than this copy.
pub fn settle(dir: &Path) {
    settle_at(dir, CURRENT);
    #[cfg(target_os = "macos")]
    let installed = bundle().ok();
    #[cfg(all(unix, not(target_os = "macos")))]
    let installed = appimage().ok();
    #[cfg(unix)]
    if let Some(folder) = installed.as_deref().and_then(Path::parent) {
        leftovers(folder);
    }
}

fn settle_at(dir: &Path, current: &str) {
    if attempt(dir).is_some_and(|attempt| !newer(&attempt.version, current)) {
        let _ = crate::files::write(&dir.join(ATTEMPT_FILE), None);
    }
    sweep(dir, |version| newer(version, current));
}

/// Staging copies of an update that was interrupted. Nothing else carries this prefix.
#[cfg(unix)]
fn leftovers(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry
            .file_name()
            .to_string_lossy()
            .starts_with(STAGE_PREFIX)
        {
            continue;
        }
        let path = entry.path();
        let _ = match entry.file_type() {
            Ok(kind) if kind.is_dir() => fs::remove_dir_all(path),
            _ => fs::remove_file(path),
        };
    }
}

// ---- Checking in the background ----

/// Looks for a newer version shortly after launch and every half hour after that. With
/// automatic updates on, it is downloaded right away and installed once the window is put away.
pub fn watch(app: AppHandle) {
    // A development build is not an installed copy.
    if cfg!(debug_assertions) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        loop {
            round(&app).await;
            tokio::time::sleep(INTERVAL).await;
        }
    });
}

async fn round(app: &AppHandle) {
    let desktop = app.state::<Desktop>();
    let Ok(manifest) = lookup(&desktop).await else {
        return;
    };
    let package = package().ok();
    let Some(offer) = offer(manifest, CURRENT, package) else {
        return;
    };
    let status = describe(&desktop.dir, Some(&offer));
    notify(app, FOUND, &status);
    let automatic = desktop.settings.lock().expect("settings lock").auto_update;
    let (Some(build), Some(package)) = (&offer.build, package) else {
        return;
    };
    if !automatic || status.paused {
        return;
    }
    // Someone pressed the button in the meantime.
    let Ok(_busy) = BUSY.try_lock() else {
        return;
    };
    let Ok(file) = download(app, &desktop, &offer.version, build).await else {
        return;
    };
    notify(app, FOUND, &describe(&desktop.dir, Some(&offer)));
    // Restarting under someone's hands would be rude. The page offers a button instead, and
    // the next round installs once the window has been closed to the tray.
    let in_use = app
        .get_webview_window("main")
        .map_or(true, |window| window.is_visible().unwrap_or(true));
    if in_use || !package.unattended() {
        return;
    }
    if swap(app, &desktop, &offer.version, package, file, true)
        .await
        .is_err()
    {
        notify(app, FOUND, &describe(&desktop.dir, Some(&offer)));
    }
}

// ---- Swapping the new copy in ----

#[cfg(unix)]
fn stamp() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos())
}

/// Quotes a path for `sh`.
#[cfg(unix)]
fn sq(path: &Path) -> Result<String> {
    let text = path.to_str().context("安装位置的路径无法识别")?;
    Ok(format!("'{}'", text.replace('\'', "'\\''")))
}

#[cfg(unix)]
fn writable(path: &Path) -> bool {
    std::process::Command::new("/bin/sh")
        .args(["-c", "test -w \"$1\"", "sh"])
        .arg(path)
        .status()
        .is_ok_and(|status| status.success())
}

/// The helper that outlives this copy: it waits for it to quit, puts the new copy in its
/// place, puts the old one back if that fails, and starts whichever is there.
#[cfg(unix)]
fn helper(
    pid: u32,
    log: &Path,
    target: &Path,
    prepared: &Path,
    cleanup: &Path,
    launch: &str,
) -> Result<String> {
    let backup = target.with_file_name(format!(".dlazy-previous-{}", stamp()));
    let (log, target, prepared) = (sq(log)?, sq(target)?, sq(prepared)?);
    let (backup, cleanup) = (sq(&backup)?, sq(cleanup)?);
    Ok(format!(
        "#!/bin/sh\n\
         exec >{log} 2>&1\n\
         date\n\
         n=0\n\
         while kill -0 {pid} 2>/dev/null; do\n\
         \x20 [ \"$n\" -lt 120 ] || {{ rm -rf {cleanup}; exit 1; }}\n\
         \x20 sleep 0.5\n\
         \x20 n=$((n+1))\n\
         done\n\
         if mv {target} {backup}; then\n\
         \x20 if mv {prepared} {target}; then\n\
         \x20   rm -rf {backup}\n\
         \x20 else\n\
         \x20   rm -rf {target}\n\
         \x20   mv {backup} {target}\n\
         \x20 fi\n\
         fi\n\
         rm -rf {cleanup}\n\
         {launch}\n"
    ))
}

#[cfg(unix)]
fn hand_over(
    app: &AppHandle,
    dir: &Path,
    target: &Path,
    prepared: &Path,
    cleanup: &Path,
    launch: &str,
) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let folder = dir.join("updates");
    fs::create_dir_all(&folder)?;
    let script = folder.join("install.sh");
    let body = helper(
        std::process::id(),
        &folder.join("install.log"),
        target,
        prepared,
        cleanup,
        launch,
    )?;
    fs::write(&script, body)?;
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700))?;
    // Detached, so that it keeps running after this copy is gone.
    let started = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(format!(
            "nohup /bin/sh {} >/dev/null 2>&1 </dev/null &",
            sq(&script)?
        ))
        .status()
        .is_ok_and(|status| status.success());
    if !started {
        bail!("无法启动更新程序");
    }
    app.exit(0);
    Ok(())
}

#[cfg(target_os = "macos")]
fn replace(
    app: &AppHandle,
    dir: &Path,
    version: &str,
    _package: Package,
    image: &Path,
    quiet: bool,
) -> Result<()> {
    let target = bundle()?;
    let folder = target.parent().context(MANUAL)?;
    if !writable(folder) || !writable(&target) {
        bail!("没有权限替换 {}，请从下载页下载新版本", target.display());
    }
    // Next to the installed copy, so that swapping is a rename on the same disk.
    let stage = folder.join(format!("{STAGE_PREFIX}{}", stamp()));
    fs::create_dir(&stage).context("无法准备更新")?;
    let prepared = stage.join(target.file_name().context(MANUAL)?);
    if let Err(error) = unpack(image, &stage, &prepared, version) {
        let _ = fs::remove_dir_all(&stage);
        return Err(error);
    }
    let launch = if quiet {
        format!("/usr/bin/open -g {} --args {BACKGROUND}", sq(&target)?)
    } else {
        format!("/usr/bin/open {}", sq(&target)?)
    };
    let handed = hand_over(app, dir, &target, &prepared, &stage, &launch);
    if handed.is_err() {
        let _ = fs::remove_dir_all(&stage);
    }
    handed
}

/// Copies the app out of the disk image and makes sure it is the version that was announced.
#[cfg(target_os = "macos")]
fn unpack(image: &Path, stage: &Path, prepared: &Path, version: &str) -> Result<()> {
    use std::process::Command;
    let run = |command: &mut Command| -> Result<String> {
        let output = command.output().context("无法准备更新")?;
        if !output.status.success() {
            bail!("无法打开安装包");
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    let mount = stage.join("image");
    fs::create_dir(&mount).context("无法准备更新")?;
    run(Command::new("/usr/bin/hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-quiet", "-mountpoint"])
        .arg(&mount)
        .arg(image))?;
    let copied = (|| {
        let app = fs::read_dir(&mount)?
            .flatten()
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|ext| ext == "app"))
            .context("安装包里没有应用程序")?;
        run(Command::new("/usr/bin/ditto").arg(&app).arg(prepared))
    })();
    let _ = Command::new("/usr/bin/hdiutil")
        .args(["detach", "-quiet", "-force"])
        .arg(&mount)
        .status();
    copied?;
    let info = prepared.join("Contents/Info.plist");
    let read = |key: &str| {
        run(Command::new("/usr/libexec/PlistBuddy")
            .args(["-c", &format!("Print :{key}")])
            .arg(&info))
    };
    if read("CFBundleIdentifier")? != "com.dlazy.desktop"
        || read("CFBundleShortVersionString")? != version
    {
        bail!("安装包与发布信息不一致，请稍后重试");
    }
    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn replace(
    app: &AppHandle,
    dir: &Path,
    _version: &str,
    _package: Package,
    image: &Path,
    quiet: bool,
) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let target = appimage()?;
    let folder = target.parent().context(MANUAL)?;
    if !writable(folder) || !writable(&target) {
        bail!("没有权限替换 {}，请从下载页下载新版本", target.display());
    }
    // Next to the installed copy, so that swapping is a rename on the same disk.
    let prepared = folder.join(format!("{STAGE_PREFIX}{}.AppImage", stamp()));
    let copied = fs::copy(image, &prepared)
        .and_then(|_| fs::set_permissions(&prepared, fs::Permissions::from_mode(0o755)));
    let background = if quiet { BACKGROUND } else { "" };
    let handed = copied.context("无法准备更新").and_then(|()| {
        let launch = format!("{} {background} >/dev/null 2>&1 &", sq(&target)?);
        hand_over(app, dir, &target, &prepared, &prepared, &launch)
    });
    if handed.is_err() {
        let _ = fs::remove_file(&prepared);
    }
    handed
}

/// The installers replace the running copy themselves and start the new one when they are done.
#[cfg(windows)]
fn replace(
    app: &AppHandle,
    _dir: &Path,
    _version: &str,
    package: Package,
    installer: &Path,
    quiet: bool,
) -> Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP: the installer outlives this copy.
    const DETACHED: u32 = 0x0000_0008 | 0x0000_0200;
    let mut command = if package == Package::Msi {
        let mut command = Command::new("msiexec.exe");
        command
            .arg("/i")
            .arg(installer)
            .args(["/passive", "/norestart", "AUTOLAUNCHAPP=True"]);
        command
    } else {
        // Passive, start dlazy again afterwards, keep the shortcuts as they are.
        let mut command = Command::new(installer);
        command.args(["/P", "/R", "/UPDATE"]);
        if quiet {
            command.args(["/ARGS", BACKGROUND]);
        }
        command
    };
    command
        .creation_flags(DETACHED)
        .spawn()
        .context("无法启动安装程序")?;
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn build(id: &str, name: &str) -> serde_json::Value {
        json!({ "id": id, "name": name, "url": format!("https://dlazy.com/api/desktop/download/v1.2.0/{name}"),
            "mirror": "", "size": 10, "sha256": "ab".repeat(32) })
    }

    #[test]
    fn versions_compare_by_number_and_a_release_replaces_its_pre_release() {
        assert!(newer("0.2.0", "0.1.9"));
        assert!(newer("v0.10.0", "0.9.0"));
        assert!(newer("1.0.0", "1.0.0-beta.1"));
        for (latest, current) in [
            ("0.1.0", "0.1.0"),
            ("0.1.0", "0.2.0"),
            ("1.0.0-beta.1", "1.0.0"),
            ("latest", "0.1.0"),
            ("1.2", "0.1.0"),
            ("1.2.x", "0.1.0"),
            ("../1.2.3", "0.1.0"),
            ("9.9.+9", "0.1.0"),
        ] {
            assert!(!newer(latest, current), "{latest} over {current}");
        }
    }

    #[test]
    fn an_update_is_offered_with_the_installer_for_this_kind_of_copy() {
        let manifest = |version: serde_json::Value| -> Manifest {
            serde_json::from_value(json!({ "version": version, "tag": "v1.2.0", "page": "", "builds": [
                build("mac", "dlazy_1.2.0_universal.dmg"),
                build("windows", "dlazy_1.2.0_x64-setup.exe"),
                { "id": "windows-msi", "name": "dlazy_1.2.0_x64_en-US.msi", "url": "https://dlazy.com/x", "size": 10 },
                build("linux-appimage", "../dlazy.AppImage"),
            ] }))
            .unwrap()
        };
        let found = offer(manifest(json!("1.2.0")), "1.1.0", Some(Package::Nsis)).unwrap();
        assert_eq!(found.version, "1.2.0");
        assert_eq!(found.build.unwrap().name, "dlazy_1.2.0_x64-setup.exe");
        // No checksum, a name that is not a plain file name, or a copy that cannot replace
        // itself: the version is still announced, for the download page.
        for package in [Some(Package::Msi), Some(Package::AppImage), None] {
            let found = offer(manifest(json!("1.2.0")), "1.1.0", package).unwrap();
            assert!(found.build.is_none(), "{package:?}");
        }
        assert!(offer(manifest(json!("1.2.0")), "1.2.0", Some(Package::Mac)).is_none());
        // Nothing has been published yet.
        assert!(offer(manifest(json!(null)), "0.1.0", Some(Package::Mac)).is_none());
    }

    #[test]
    fn installers_are_only_taken_from_the_site_or_the_project_releases() {
        let base = "https://dlazy.com";
        assert!(trusted(
            "https://dlazy.com/api/desktop/download/v1/a.dmg",
            base
        ));
        assert!(trusted(
            "https://github.com/dlazy-ai/dlazy-app/releases/download/v1/a.dmg",
            base
        ));
        for url in [
            "",
            "https://dlazy.com.evil.example/a.dmg",
            "http://github.com/a.dmg",
            "https://example.com/a.dmg",
        ] {
            assert!(!trusted(url, base), "{url}");
        }
    }

    #[test]
    fn a_download_is_accepted_only_with_the_published_size_and_checksum() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dlazy.dmg");
        fs::write(&path, b"installer").unwrap();
        let mut published: Build = serde_json::from_value(build("mac", "dlazy.dmg")).unwrap();
        published.size = 9;
        published.sha256 = sha256(&path).unwrap().to_uppercase();
        assert!(intact(&path, &published));
        fs::write(&path, b"tampered!").unwrap();
        assert!(!intact(&path, &published));
        fs::write(&path, b"installer and more").unwrap();
        assert!(!intact(&path, &published));
        assert!(!intact(&dir.path().join("missing.dmg"), &published));
    }

    #[test]
    fn an_unfinished_update_pauses_until_this_copy_has_caught_up() {
        let dir = tempfile::tempdir().unwrap();
        for version in ["0.9.0", "1.0.0", "1.1.0"] {
            fs::create_dir_all(cache(dir.path(), version)).unwrap();
        }
        record(dir.path(), "1.1.0", Some("failed".into()));
        // Still on the old version after the restart: the note and the installer stay.
        settle_at(dir.path(), "1.0.0");
        assert_eq!(
            attempt(dir.path()).unwrap().error.as_deref(),
            Some("failed")
        );
        assert!(!cache(dir.path(), "0.9.0").exists() && !cache(dir.path(), "1.0.0").exists());
        assert!(cache(dir.path(), "1.1.0").exists());
        settle_at(dir.path(), "1.1.0");
        assert!(attempt(dir.path()).is_none());
        assert!(!cache(dir.path(), "1.1.0").exists());
    }

    #[cfg(unix)]
    #[test]
    fn the_helper_swaps_the_new_copy_in_and_keeps_the_old_one_when_it_cannot() {
        use std::process::Command;
        let dir = tempfile::tempdir().unwrap();
        // A folder with a quote and a space in its name, as a home folder may have.
        let root = dir.path().join("it's here");
        let (target, stage) = (root.join("dlazy.app"), root.join(".dlazy-update-1"));
        let prepared = stage.join("dlazy.app");
        fs::create_dir_all(&target).unwrap();
        fs::create_dir_all(&prepared).unwrap();
        fs::write(target.join("version"), "old").unwrap();
        fs::write(prepared.join("version"), "new").unwrap();
        // The process the helper waits for has already quit.
        let mut gone = Command::new("/bin/sh")
            .args(["-c", "exit 0"])
            .spawn()
            .unwrap();
        let pid = gone.id();
        gone.wait().unwrap();
        let (log, started) = (root.join("install.log"), root.join("started"));
        let launch = format!("touch {}", sq(&started).unwrap());
        let run = |prepared: &Path| {
            let body = helper(pid, &log, &target, prepared, &stage, &launch).unwrap();
            let script = root.join("install.sh");
            fs::write(&script, body).unwrap();
            assert!(Command::new("/bin/sh")
                .arg(&script)
                .status()
                .unwrap()
                .success());
            let names = fs::read_dir(&root).unwrap().flatten();
            let mut names: Vec<_> = names
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        };
        let left = ["dlazy.app", "install.log", "install.sh", "started"];
        assert_eq!(run(&prepared), left);
        assert_eq!(fs::read_to_string(target.join("version")).unwrap(), "new");

        // The new copy vanished before the swap: the installed one is put back and started.
        fs::remove_file(&started).unwrap();
        assert_eq!(run(&stage.join("missing.app")), left);
        assert_eq!(fs::read_to_string(target.join("version")).unwrap(), "new");

        fs::create_dir_all(root.join(".dlazy-update-2/dlazy.app")).unwrap();
        fs::write(root.join(".dlazy-update-3.AppImage"), "").unwrap();
        leftovers(&root);
        assert_eq!(run(&stage.join("missing.app")), left);
    }
}
