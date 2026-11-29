use anyhow::{Context, Result};
use serde::Serialize;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Copy, Serialize)]
pub struct Tool {
    pub id: &'static str,
    pub name: &'static str,
    pub vendor: &'static str,
    pub protocol: Option<&'static str>,
    pub catalog: bool,
    pub select_in_tool: bool,
    /// The tool whose configuration files this one reads. Both then share one applied state.
    pub shares: Option<&'static str>,
    #[serde(skip)]
    pub binary: Option<&'static str>,
    /// Names of the desktop application, most likely first.
    #[serde(skip)]
    pub desktop: &'static [&'static str],
    #[serde(skip)]
    pub url: &'static str,
}

impl Tool {
    /// Identifies the configuration this tool reads and the restore record that protects it.
    pub fn config(&self) -> &'static str {
        self.shares.unwrap_or(self.id)
    }
}

macro_rules! cli {
    ($id:literal, $name:literal, $vendor:literal, $bin:literal, $url:literal, $proto:expr, $catalog:expr, $picker:expr) => {
        Tool {
            id: $id,
            name: $name,
            vendor: $vendor,
            binary: Some($bin),
            desktop: &[],
            url: $url,
            protocol: $proto,
            catalog: $catalog,
            select_in_tool: $picker,
            shares: None,
        }
    };
}

pub const TOOLS: &[Tool] = &[
    cli!(
        "claude",
        "Claude Code",
        "Anthropic",
        "claude",
        "https://code.claude.com/docs/en/setup",
        Some("anthropic"),
        false,
        false
    ),
    Tool {
        id: "claude-desktop",
        name: "Claude Desktop",
        vendor: "Anthropic",
        binary: None,
        desktop: &["Claude"],
        url: "https://claude.com/download",
        protocol: Some("anthropic"),
        catalog: false,
        select_in_tool: false,
        shares: None,
    },
    cli!(
        "codex",
        "Codex CLI",
        "OpenAI",
        "codex",
        "https://developers.openai.com/codex/cli",
        Some("openai"),
        false,
        false
    ),
    // The ChatGPT desktop app ships Codex and reads the same ~/.codex/config.toml.
    Tool {
        id: "chatgpt",
        name: "ChatGPT Desktop",
        vendor: "OpenAI",
        binary: None,
        desktop: &["ChatGPT", "Codex"],
        url: "https://chatgpt.com/download",
        protocol: Some("openai"),
        catalog: false,
        select_in_tool: false,
        shares: Some("codex"),
    },
    cli!(
        "gemini",
        "Gemini CLI",
        "Google",
        "gemini",
        "https://geminicli.com/docs/get-started/installation/",
        Some("gemini"),
        false,
        false
    ),
    cli!(
        "opencode",
        "OpenCode",
        "Anomaly",
        "opencode",
        "https://opencode.ai/download",
        Some("openai"),
        true,
        false
    ),
    cli!(
        "openclaw",
        "OpenClaw",
        "OpenClaw",
        "openclaw",
        "https://docs.openclaw.ai/install",
        Some("openai"),
        true,
        false
    ),
    cli!(
        "hermes",
        "Hermes Agent",
        "Nous Research",
        "hermes",
        "https://hermes-agent.nousresearch.com/docs/getting-started/installation",
        Some("openai"),
        false,
        false
    ),
    cli!(
        "grokbuild",
        "Grok Build",
        "xAI",
        "grok",
        "https://x.ai/build",
        Some("openai"),
        true,
        false
    ),
    cli!(
        "pi",
        "Pi",
        "Earendil",
        "pi",
        "https://pi.dev/",
        Some("openai"),
        true,
        true
    ),
    cli!(
        "omp",
        "Oh My Pi",
        "Oh My Pi",
        "omp",
        "https://omp.sh/",
        Some("openai"),
        true,
        true
    ),
    cli!(
        "dsh",
        "DeepSeek Harness",
        "DeepSeek",
        "dsh",
        "https://github.com/deepseek-ai/dsh",
        Some("openai"),
        true,
        true
    ),
    cli!(
        "mcode",
        "MiniMax Code",
        "MiniMax",
        "mcode",
        "https://code.minimax.io/",
        Some("openai"),
        true,
        false
    ),
    cli!(
        "kimi",
        "Kimi Code",
        "Moonshot AI",
        "kimi",
        "https://code.kimi.com/",
        Some("openai"),
        true,
        false
    ),
    cli!(
        "agy",
        "Antigravity CLI",
        "Google",
        "agy",
        "https://antigravity.google/cli",
        Some("gemini"),
        false,
        false
    ),
    cli!(
        "copilot",
        "GitHub Copilot CLI",
        "GitHub",
        "copilot",
        "https://github.com/features/copilot/cli",
        Some("openai"),
        true,
        true
    ),
    cli!(
        "codebuddy",
        "CodeBuddy Code",
        "腾讯",
        "codebuddy",
        "https://www.codebuddy.ai/cli",
        Some("openai"),
        true,
        true
    ),
    Tool {
        id: "workbuddy",
        name: "WorkBuddy",
        vendor: "腾讯",
        binary: None,
        desktop: &["WorkBuddy"],
        url: "https://www.codebuddy.cn/work/",
        protocol: Some("openai"),
        catalog: true,
        select_in_tool: true,
        shares: None,
    },
    Tool {
        id: "zcode",
        name: "ZCode",
        vendor: "智谱",
        binary: Some("zcode"),
        desktop: &["ZCode"],
        url: "https://zcode.z.ai/",
        protocol: Some("openai"),
        catalog: true,
        select_in_tool: true,
        shares: None,
    },
];

pub fn find(id: &str) -> Result<Tool> {
    TOOLS
        .iter()
        .find(|tool| tool.id == id)
        .copied()
        .context("未找到该工具")
}

pub fn dir(home: &Path, variable: &str, fallback: &str) -> PathBuf {
    env::var_os(variable)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(fallback))
}

fn executable(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(windows)]
    {
        meta.is_file()
    }
}

/// `bin` folders of every installed version, newest first.
fn version_bins(base: &Path) -> Vec<PathBuf> {
    let mut versions: Vec<_> = fs::read_dir(base)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            // Compare "v9.11.2" and "v22.3.0" by number, not by letter.
            let rank: Vec<u64> = name
                .split(|c: char| !c.is_ascii_digit())
                .filter_map(|part| part.parse().ok())
                .collect();
            (rank, entry.path().join("bin"))
        })
        .collect();
    versions.sort_by(|left, right| right.cmp(left));
    versions.into_iter().map(|(_, path)| path).collect()
}

/// The PATH of the user's login shell. A desktop app started from the Dock or a launcher does
/// not inherit it, so tools installed through nvm, mise, Homebrew and friends would be missed.
#[cfg(all(unix, not(test)))]
fn shell_path() -> &'static [PathBuf] {
    use std::{io::Read, process::Stdio, sync::mpsc, sync::OnceLock, time::Duration};
    static CACHE: OnceLock<Vec<PathBuf>> = OnceLock::new();
    CACHE.get_or_init(|| {
        const MARK: &str = "__DLAZY_PATH__";
        let Some(shell) = env::var_os("SHELL")
            .map(PathBuf::from)
            .filter(|shell| shell.is_absolute())
        else {
            return Vec::new();
        };
        let known = shell
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| matches!(name, "zsh" | "bash" | "fish"));
        if !known {
            return Vec::new();
        }
        let Ok(mut child) = Command::new(&shell)
            .args([
                "-lic",
                &format!("echo {MARK}; /usr/bin/printenv PATH; echo {MARK}"),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return Vec::new();
        };
        let (send, receive) = mpsc::channel();
        if let Some(mut stdout) = child.stdout.take() {
            std::thread::spawn(move || {
                let mut text = String::new();
                let _ = stdout.read_to_string(&mut text);
                let _ = send.send(text);
            });
        }
        // A shell profile that waits for input must not hold up the app.
        let text = receive
            .recv_timeout(Duration::from_secs(4))
            .unwrap_or_default();
        let _ = child.kill();
        let _ = child.wait();
        let mut parts = text.split(MARK);
        parts.next();
        parts
            .next()
            .map(|path| {
                env::split_paths(path.trim())
                    .filter(|p| p.is_absolute())
                    .collect()
            })
            .unwrap_or_default()
    })
}

#[cfg(not(all(unix, not(test))))]
fn shell_path() -> &'static [PathBuf] {
    &[]
}

pub fn search_path(home: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<_> = env::var_os("PATH")
        .iter()
        .flat_map(env::split_paths)
        .filter(|p| p.is_absolute())
        .collect();
    paths.extend(shell_path().iter().cloned());
    paths.extend(
        [
            ".local/bin",
            "bin",
            ".npm-global/bin",
            ".npm/bin",
            ".bun/bin",
            ".deno/bin",
            ".volta/bin",
            ".cargo/bin",
            "go/bin",
            "n/bin",
            ".yarn/bin",
            ".local/share/mise/shims",
            ".asdf/shims",
            ".opencode/bin",
            ".grok/bin",
            ".minimax-code/bin",
            ".minimax-code",
            ".kimi-code/bin",
            ".pi/agent/bin",
            ".hermes/hermes-agent/venv/bin",
            ".antigravity/bin",
            ".local/share/pnpm",
            "Library/pnpm",
            "AppData/Roaming/npm",
            "AppData/Local/pnpm",
            "scoop/shims",
        ]
        .map(|p| home.join(p)),
    );
    paths.extend(version_bins(&home.join(".nvm/versions/node")));
    paths.extend(version_bins(&home.join("Library/Python")));
    paths.extend(
        version_bins(&home.join(".local/share/fnm/node-versions"))
            .into_iter()
            .map(|p| p.parent().unwrap().join("installation/bin")),
    );
    for var in [
        "PNPM_HOME",
        "VOLTA_HOME",
        "NVM_SYMLINK",
        "GROK_BIN_DIR",
        "MCODE_INSTALL_DIR",
        "ProgramFiles",
        "LOCALAPPDATA",
    ] {
        if let Some(value) = env::var_os(var)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
        {
            paths.push(value.clone());
            paths.push(value.join("bin"));
            if var == "ProgramFiles" {
                paths.push(value.join("nodejs"));
            }
            if var == "LOCALAPPDATA" {
                paths.push(value.join("Microsoft/WindowsApps"));
            }
        }
    }
    paths.extend(
        [
            "/opt/homebrew/bin",
            "/usr/local/bin",
            "/usr/bin",
            "/bin",
            "/snap/bin",
        ]
        .map(PathBuf::from),
    );
    let mut seen = std::collections::HashSet::new();
    paths.retain(|path| seen.insert(path.clone()));
    paths
}

pub enum Program {
    /// A desktop application the system opens.
    App(PathBuf),
    /// A command that needs a terminal.
    Cli(PathBuf),
}

fn desktop_app(tool: Tool, home: &Path) -> Option<PathBuf> {
    tool.desktop.iter().find_map(|name| {
        if cfg!(target_os = "macos") {
            [
                PathBuf::from(format!("/Applications/{name}.app")),
                home.join(format!("Applications/{name}.app")),
            ]
            .into_iter()
            .find(|bundle| {
                let resources = bundle.join("Contents/Resources");
                // Only the ChatGPT app that ships Codex reads ~/.codex/config.toml.
                bundle.is_dir()
                    && (tool.id != "chatgpt"
                        || *name != "ChatGPT"
                        || resources.join("codex-cli").exists()
                        || resources.join("codex").exists())
            })
        } else if cfg!(windows) {
            let mut found: Vec<_> = ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)"]
                .iter()
                .filter_map(env::var_os)
                .map(PathBuf::from)
                .flat_map(|root| {
                    [
                        root.join(format!("{name}/{name}.exe")),
                        root.join(format!("Programs/{name}/{name}.exe")),
                        // Squirrel installs, such as %LOCALAPPDATA%\AnthropicClaude\claude.exe.
                        root.join(format!("{}{name}/{name}.exe", tool.vendor)),
                    ]
                })
                .collect();
            found.retain(|path| executable(path));
            found.into_iter().next()
        } else {
            let command = name.to_lowercase();
            // `claude` and `codex` on Linux are the command-line tools, not the desktop apps.
            if TOOLS
                .iter()
                .any(|other| other.binary == Some(command.as_str()))
                && tool.binary != Some(command.as_str())
            {
                return None;
            }
            [
                PathBuf::from(format!("/usr/bin/{command}")),
                PathBuf::from(format!("/opt/{name}/{command}")),
                home.join(format!(".local/bin/{command}")),
            ]
            .into_iter()
            .find(|path| executable(path))
        }
    })
}

pub fn locate(tool: Tool, home: &Path, paths: &[PathBuf]) -> Option<Program> {
    if let Some(app) = desktop_app(tool, home) {
        return Some(Program::App(app));
    }
    let binary = tool.binary?;
    paths.iter().find_map(|dir| {
        let extensions: &[&str] = if cfg!(windows) {
            &[".exe", ".cmd", ".bat"]
        } else {
            &[""]
        };
        extensions
            .iter()
            .map(|ext| dir.join(format!("{binary}{ext}")))
            .find(|p| executable(p))
            .map(Program::Cli)
    })
}

#[cfg(unix)]
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

#[cfg(windows)]
type LaunchEnvironment = (Vec<(&'static str, String)>, Option<String>);

#[cfg(windows)]
fn agy_environment(path: &Path) -> Result<LaunchEnvironment> {
    let raw = crate::files::read(path)?.context("Antigravity 的启动设置不存在")?;
    let mut vars = Vec::new();
    let mut model = None;
    for (name, val) in raw.lines().filter_map(|line| line.split_once('=')) {
        match name {
            "GEMINI_API_KEY" => vars.push(("GEMINI_API_KEY", val.to_owned())),
            "GOOGLE_GEMINI_BASE_URL" => vars.push(("GOOGLE_GEMINI_BASE_URL", val.to_owned())),
            "DLAZY_AGY_MODEL" => model = Some(val.to_owned()),
            _ => {}
        }
    }
    Ok((vars, model))
}

/// Runs a script in a new terminal window.
#[cfg(unix)]
fn open_script(script: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(script, fs::Permissions::from_mode(0o700))?;
    #[cfg(target_os = "macos")]
    {
        // `.command` files open in the terminal the user has chosen for them.
        Command::new("/usr/bin/open").arg(script).spawn()?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        for (term, flag) in [
            ("x-terminal-emulator", "-e"),
            ("gnome-terminal", "--"),
            ("ptyxis", "--"),
            ("kgx", "-e"),
            ("konsole", "-e"),
            ("xfce4-terminal", "-x"),
            ("alacritty", "-e"),
            ("kitty", "-e"),
            ("xterm", "-e"),
        ] {
            if Command::new(term).arg(flag).arg(script).spawn().is_ok() {
                return Ok(());
            }
        }
        anyhow::bail!("未找到可用的终端应用");
    }
}

/// The arguments that make a tool continue one of its earlier sessions.
pub fn resume_args(tool: &str, session: &str) -> Option<Vec<String>> {
    match tool {
        "claude" | "gemini" => Some(vec!["--resume".into(), session.into()]),
        "codex" => Some(vec!["resume".into(), session.into()]),
        _ => None,
    }
}

/// Opens a terminal in the session's folder and continues the session there.
pub fn resume(tool: Tool, session: &str, project: &str, home: &Path, app_dir: &Path) -> Result<()> {
    let args = resume_args(tool.id, session).context("这个会话无法在终端继续")?;
    let paths = search_path(home);
    let Some(Program::Cli(program)) = locate(tool, home, &paths) else {
        anyhow::bail!("没有找到工具，请安装后重新检测");
    };
    let folder = Some(Path::new(project))
        .filter(|folder| folder.is_absolute() && folder.is_dir())
        .unwrap_or(home);
    let path_env = env::join_paths(
        program
            .parent()
            .into_iter()
            .map(Path::to_path_buf)
            .chain(paths),
    )?;
    #[cfg(unix)]
    {
        let body = format!(
            "#!/bin/sh\nexport PATH={}\ncd {}\nexec {} {}\n",
            shell_quote(&path_env.to_string_lossy()),
            shell_quote(&folder.to_string_lossy()),
            shell_quote(&program.to_string_lossy()),
            args.iter()
                .map(|arg| shell_quote(arg))
                .collect::<Vec<_>>()
                .join(" ")
        );
        let script = app_dir.join(format!("resume-{}.command", tool.id));
        crate::files::write(&script, Some(&body))?;
        open_script(&script)?;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        Command::new(program)
            .args(args)
            .current_dir(folder)
            .env("PATH", path_env)
            .creation_flags(0x10)
            .spawn()
            .context("无法打开终端")?;
    }
    Ok(())
}

#[derive(Clone, Serialize)]
pub struct Installed {
    pub id: &'static str,
    /// Where the program was found.
    pub path: String,
    /// Empty when the program did not say.
    pub version: String,
}

/// The first word that looks like a version number, such as `2.1.4` in `2.1.4 (Claude Code)`.
fn version_in(output: &str) -> Option<String> {
    output
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | '/'))
        .map(|word| word.trim_start_matches('v'))
        .find(|word| {
            word.starts_with(|c: char| c.is_ascii_digit())
                && word.contains('.')
                && word.len() <= 40
                && word
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_'))
        })
        .map(str::to_owned)
}

/// Runs a short command and returns what it printed, or nothing when it takes too long.
fn answer(command: &mut Command) -> Option<String> {
    use std::{
        io::Read,
        process::Stdio,
        time::{Duration, Instant},
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Do not flash a console window.
        command.creation_flags(0x0800_0000);
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut pipe = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = pipe.by_ref().take(4096).read_to_end(&mut out);
        out
    });
    let deadline = Instant::now() + Duration::from_secs(6);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(40)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }
    reader
        .join()
        .ok()
        .map(|out| String::from_utf8_lossy(&out).into_owned())
}

fn version_of(program: &Program, home: &Path, path_env: &std::ffi::OsStr) -> String {
    match program {
        Program::Cli(path) => answer(
            Command::new(path)
                .arg("--version")
                .current_dir(home)
                .env("PATH", path_env)
                .env("NO_COLOR", "1")
                .env("CI", "1"),
        )
        .as_deref()
        .and_then(version_in),
        Program::App(app) => {
            if cfg!(target_os = "macos") {
                answer(
                    Command::new("/usr/bin/defaults")
                        .arg("read")
                        .arg(app.join("Contents/Info"))
                        .arg("CFBundleShortVersionString"),
                )
                .as_deref()
                .and_then(version_in)
            } else {
                None
            }
        }
    }
    .unwrap_or_default()
}

static VERSIONS: std::sync::Mutex<Option<Vec<Installed>>> = std::sync::Mutex::new(None);

/// Where each installed tool is and which version it reports. Asking every program takes a
/// moment, so the answer is kept until `refresh` asks again.
pub fn versions(home: &Path, refresh: bool) -> Vec<Installed> {
    if !refresh {
        if let Some(known) = VERSIONS.lock().ok().and_then(|known| known.clone()) {
            return known;
        }
    }
    let paths = search_path(home);
    let path_env = env::join_paths(&paths).unwrap_or_default();
    let found: Vec<(Tool, Program)> = TOOLS
        .iter()
        .filter_map(|tool| locate(*tool, home, &paths).map(|program| (*tool, program)))
        .collect();
    let list: Vec<Installed> = std::thread::scope(|scope| {
        let asked: Vec<_> = found
            .iter()
            .map(|(tool, program)| {
                let path_env = &path_env;
                scope.spawn(move || Installed {
                    id: tool.id,
                    path: match program {
                        Program::App(path) | Program::Cli(path) => path.to_string_lossy().into_owned(),
                    },
                    version: version_of(program, home, path_env),
                })
            })
            .collect();
        asked.into_iter().filter_map(|job| job.join().ok()).collect()
    });
    if let Ok(mut known) = VERSIONS.lock() {
        *known = Some(list.clone());
    }
    list
}

pub fn launch(tool: Tool, home: &Path, app_dir: &Path, agy_config: Option<&Path>) -> Result<()> {
    let paths = search_path(home);
    let program = match locate(tool, home, &paths).context("没有找到工具，请安装后重新检测")?
    {
        Program::App(app) => {
            if cfg!(any(target_os = "macos", windows)) {
                open::that_detached(&app).context("无法启动此应用")?;
            } else {
                Command::new(&app)
                    .current_dir(home)
                    .spawn()
                    .context("无法启动此应用")?;
            }
            return Ok(());
        }
        Program::Cli(program) => program,
    };
    let path_env = env::join_paths(
        program
            .parent()
            .into_iter()
            .map(Path::to_path_buf)
            .chain(paths),
    )?;
    let args: &[&str] = if tool.id == "openclaw" { &["tui"] } else { &[] };
    // Antigravity takes the profile folder as a single `--gemini_dir=<folder>` argument.
    let profile = format!("--gemini_dir={}", app_dir.join("agy-profile").display());
    #[cfg(unix)]
    {
        let mut body = format!(
            "#!/bin/sh\nexport PATH={}\ncd {}\n",
            shell_quote(&path_env.to_string_lossy()),
            shell_quote(&home.to_string_lossy())
        );
        if let Some(config) = agy_config {
            let profile = shell_quote(&profile);
            // Read the current values as data. A saved launch script does not contain the key.
            let env_file = shell_quote(&config.to_string_lossy());
            body.push_str(&format!(
                r#"if [ -f {env_file} ]; then
    set -- {profile}
    while IFS='=' read -r name value; do
        case "$name" in
            GEMINI_API_KEY) export GEMINI_API_KEY="$value" ;;
            GOOGLE_GEMINI_BASE_URL) export GOOGLE_GEMINI_BASE_URL="$value" ;;
            DLAZY_AGY_MODEL) set -- "$@" --model "$value" ;;
        esac
    done < {env_file}
fi
"#
            ));
        }
        body.push_str(&format!(
            "exec {}{} \"$@\"\n",
            shell_quote(&program.to_string_lossy()),
            if args.is_empty() {
                String::new()
            } else {
                format!(" {}", args.join(" "))
            }
        ));
        let script = app_dir.join(format!("launch-{}.command", tool.id));
        crate::files::write(&script, Some(&body))?;
        open_script(&script)?;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = Command::new(program);
        command
            .args(args)
            .current_dir(home)
            .env("PATH", path_env)
            .creation_flags(0x10);
        if let Some(config) = agy_config {
            command.arg(profile);
            let (vars, model) = agy_environment(config)?;
            command.envs(vars);
            if let Some(model) = model {
                command.arg("--model").arg(model);
            }
        }
        command.spawn().context("无法打开终端")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_version_comes_first() -> Result<()> {
        let dir = tempfile::tempdir()?;
        for version in ["v9.11.2", "v22.3.0", "v18.20.4"] {
            fs::create_dir_all(dir.path().join(version).join("bin"))?;
        }
        let order: Vec<_> = version_bins(dir.path())
            .iter()
            .map(|path| path.strip_prefix(dir.path()).unwrap().to_owned())
            .collect();
        assert_eq!(
            order,
            ["v22.3.0/bin", "v18.20.4/bin", "v9.11.2/bin"].map(PathBuf::from)
        );
        Ok(())
    }

    #[test]
    fn a_version_is_picked_out_of_what_a_program_prints() {
        for (printed, version) in [
            ("2.1.4 (Claude Code)", "2.1.4"),
            ("codex-cli 0.63.0\n", "0.63.0"),
            ("v1.2.3-beta.1", "1.2.3-beta.1"),
            ("opencode/1.0.80 darwin-arm64", "1.0.80"),
            ("OpenClaw 2026.11.3, build 9", "2026.11.3"),
        ] {
            assert_eq!(version_in(printed).as_deref(), Some(version), "{printed}");
        }
        assert_eq!(version_in("command not found"), None);
        assert_eq!(resume_args("codex", "abc"), Some(vec!["resume".into(), "abc".into()]));
        assert_eq!(resume_args("opencode", "abc"), None);
    }

    #[test]
    fn shared_tools_point_at_a_tool_with_its_own_config() {
        for tool in TOOLS {
            let owner = find(tool.config()).unwrap();
            assert!(owner.shares.is_none(), "{}", tool.id);
            assert_eq!(owner.protocol, tool.protocol, "{}", tool.id);
        }
    }
}
