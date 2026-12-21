//! The library: instructions, MCP servers and skills that are kept once and handed to
//! each coding tool.
//!
//! Keeping one copy and linking it into every tool follows cc-switch
//! (https://github.com/farion1231/cc-switch, MIT, Copyright (c) 2025 Jason Young).
//! The code here is written for dlazy and shares none of its source.

use crate::{adapters, files, tools};
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use toml_edit::{value, Array, DocumentMut, InlineTable, Item, Table};

/// The tools that read an instruction file and MCP servers.
const AGENTS: [&str; 3] = ["claude", "codex", "opencode"];
/// Where skills can be linked: the tools, and the folder several of them share.
const SHELVES: [&str; 4] = ["claude", "codex", "opencode", "agents"];

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as i64)
}

fn root(app: &Path) -> PathBuf {
    app.join("library")
}

// ───────────────────────────── Instructions ─────────────────────────────

const PROMPTS: &str = "prompts.json";
/// Earlier versions of instruction files that are kept.
const BACKUPS: usize = 40;

/// A piece of instruction text the user keeps to write into tools.
#[derive(Clone, Serialize, Deserialize)]
pub struct Prompt {
    id: String,
    name: String,
    content: String,
    updated: i64,
}

/// The instruction file of one tool.
#[derive(Serialize)]
pub struct Target {
    tool: &'static str,
    path: String,
    exists: bool,
    content: String,
}

#[derive(Serialize)]
pub struct Prompts {
    prompts: Vec<Prompt>,
    targets: Vec<Target>,
}

fn instruction(home: &Path, tool: &str) -> Result<PathBuf> {
    Ok(match tool {
        "claude" => tools::dir(home, "CLAUDE_CONFIG_DIR", ".claude").join("CLAUDE.md"),
        "codex" => tools::dir(home, "CODEX_HOME", ".codex").join("AGENTS.md"),
        "opencode" => adapters::opencode_dir(home).join("AGENTS.md"),
        _ => bail!("这个工具没有指令文件"),
    })
}

/// Reads a text file, also through a link, unless it is too large to be one.
fn text(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    (meta.is_file() && meta.len() <= 2 * 1024 * 1024)
        .then(|| fs::read_to_string(path).ok())
        .flatten()
}

fn load_prompts(app: &Path) -> Result<Vec<Prompt>> {
    match files::read(&root(app).join(PROMPTS))? {
        Some(raw) => serde_json::from_str(&raw).context("无法读取已保存的指令"),
        None => Ok(Vec::new()),
    }
}

fn store_prompts(app: &Path, prompts: &[Prompt]) -> Result<()> {
    files::write(
        &root(app).join(PROMPTS),
        Some(&serde_json::to_string_pretty(prompts)?),
    )
    .context("无法保存指令")
}

pub fn prompts(home: &Path, app: &Path) -> Result<Prompts> {
    let mut prompts = load_prompts(app)?;
    prompts.sort_by_key(|prompt| std::cmp::Reverse(prompt.updated));
    let targets = AGENTS
        .iter()
        .map(|tool| {
            let path = instruction(home, tool)?;
            let content = text(&path);
            Ok(Target {
                tool,
                path: path.display().to_string(),
                exists: content.is_some(),
                content: content.unwrap_or_default(),
            })
        })
        .collect::<Result<_>>()?;
    Ok(Prompts { prompts, targets })
}

pub fn save_prompt(app: &Path, id: Option<&str>, name: &str, content: &str) -> Result<Prompt> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        bail!("请填写不超过 80 个字的名称");
    }
    if content.trim().is_empty() {
        bail!("请填写指令内容");
    }
    if content.len() > 512 * 1024 {
        bail!("指令内容太长");
    }
    let mut prompts = load_prompts(app)?;
    let prompt = Prompt {
        id: id.map_or_else(|| uuid::Uuid::new_v4().to_string(), str::to_string),
        name: name.to_string(),
        content: content.to_string(),
        updated: now(),
    };
    match prompts.iter_mut().find(|row| row.id == prompt.id) {
        Some(row) => *row = prompt.clone(),
        None if id.is_some() => bail!("没有找到这条指令，请刷新后重试"),
        None => prompts.push(prompt.clone()),
    }
    store_prompts(app, &prompts)?;
    Ok(prompt)
}

pub fn delete_prompt(app: &Path, id: &str) -> Result<()> {
    let mut prompts = load_prompts(app)?;
    prompts.retain(|row| row.id != id);
    store_prompts(app, &prompts)
}

/// Replaces a tool's instruction file. What it held before is kept beside the library.
/// Empty text removes the file.
pub fn write_instruction(home: &Path, app: &Path, tool: &str, content: &str) -> Result<()> {
    let path = instruction(home, tool)?;
    // A file that is a link into a dotfiles folder is written where it really is.
    let path = fs::canonicalize(&path).unwrap_or(path);
    if content.len() > 512 * 1024 {
        bail!("指令内容太长");
    }
    (|| {
        if let Some(before) = text(&path).filter(|before| !before.trim().is_empty()) {
            if before == content {
                return Ok(());
            }
            let folder = root(app).join("backups");
            files::write(&folder.join(format!("{tool}-{}.md", now())), Some(&before))?;
            let mut kept: Vec<_> = fs::read_dir(&folder)?
                .flatten()
                .map(|entry| entry.path())
                .collect();
            kept.sort_by_key(|path| {
                let stamp = path
                    .file_stem()
                    .and_then(|name| name.to_str())
                    .unwrap_or("");
                std::cmp::Reverse(
                    stamp
                        .rsplit('-')
                        .next()
                        .unwrap_or("")
                        .parse::<i64>()
                        .unwrap_or(0),
                )
            });
            for old in kept.iter().skip(BACKUPS) {
                let _ = fs::remove_file(old);
            }
        } else if path.exists() && !path.is_file() {
            bail!("指令文件不可安全编辑");
        }
        files::write(&path, (!content.trim().is_empty()).then_some(content))
    })()
    .context("无法写入指令文件")
}

// ───────────────────────────── MCP servers ─────────────────────────────

const SERVERS: &str = "mcp.json";

/// How one MCP server is started or reached, in the terms every tool shares.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Spec {
    /// `stdio`, `http` or `sse`.
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    command: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    env: BTreeMap<String, String>,
    #[serde(default)]
    url: String,
    #[serde(default)]
    headers: BTreeMap<String, String>,
}

impl Spec {
    fn check(&self) -> Result<()> {
        match self.kind.as_str() {
            "stdio" if self.command.trim().is_empty() => bail!("请填写启动命令"),
            "stdio" => Ok(()),
            "http" | "sse"
                if !(self.url.starts_with("http://") || self.url.starts_with("https://")) =>
            {
                bail!("请填写以 http:// 或 https:// 开头的地址")
            }
            "http" | "sse" => Ok(()),
            _ => bail!("无法识别的 MCP 服务类型"),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Shelf {
    #[serde(default)]
    servers: BTreeMap<String, Spec>,
}

#[derive(Serialize)]
pub struct Server {
    name: String,
    #[serde(flatten)]
    spec: Spec,
    /// Kept in the library, so it can be turned on in any tool.
    stored: bool,
    /// The tools it is turned on in.
    tools: Vec<&'static str>,
}

#[derive(Serialize)]
pub struct Reader {
    tool: &'static str,
    path: String,
    /// Why this tool's settings could not be read.
    error: Option<String>,
}

#[derive(Serialize)]
pub struct Mcp {
    servers: Vec<Server>,
    tools: Vec<Reader>,
}

fn mcp_file(home: &Path, tool: &str) -> Result<PathBuf> {
    Ok(match tool {
        "claude" => {
            let folder = tools::dir(home, "CLAUDE_CONFIG_DIR", ".claude");
            if folder == home.join(".claude") {
                home.join(".claude.json")
            } else {
                folder.join(".claude.json")
            }
        }
        "codex" => tools::dir(home, "CODEX_HOME", ".codex").join("config.toml"),
        "opencode" => adapters::opencode_config(home),
        _ => bail!("这个工具不支持 MCP 服务"),
    })
}

fn pairs(value: Option<&Value>) -> BTreeMap<String, String> {
    value
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

fn list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Reads one server out of a JSON settings file. The flag says whether it is switched on.
fn decode(tool: &str, entry: &Value) -> Option<(Spec, bool)> {
    let word = |key: &str| {
        entry
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let on = entry.get("enabled").and_then(Value::as_bool) != Some(false)
        && entry.get("disabled").and_then(Value::as_bool) != Some(true);
    let remote = |kind: &str, url: String| Spec {
        kind: kind.into(),
        url,
        headers: pairs(entry.get("headers")),
        ..Spec::default()
    };
    let spec = if tool == "opencode" {
        if word("type") == "remote" {
            remote("http", word("url"))
        } else {
            let mut command = list(entry.get("command"));
            if command.is_empty() {
                return None;
            }
            Spec {
                kind: "stdio".into(),
                command: command.remove(0),
                args: command,
                env: pairs(entry.get("environment")),
                ..Spec::default()
            }
        }
    } else if !word("command").is_empty() {
        Spec {
            kind: "stdio".into(),
            command: word("command"),
            args: list(entry.get("args")),
            env: pairs(entry.get("env")),
            ..Spec::default()
        }
    } else {
        let sse = word("type") == "sse";
        remote(if sse { "sse" } else { "http" }, word("url"))
    };
    (spec.kind == "stdio" || !spec.url.is_empty()).then_some((spec, on))
}

/// Writes one server into the shape a tool's JSON settings use. Fields the tool added
/// itself, such as a timeout, stay.
fn encode(tool: &str, spec: &Spec, entry: &mut Map<String, Value>) {
    for key in [
        "type",
        "command",
        "args",
        "env",
        "environment",
        "url",
        "headers",
        "enabled",
        "disabled",
    ] {
        entry.shift_remove(key);
    }
    let stdio = spec.kind == "stdio";
    match tool {
        "opencode" if stdio => {
            let mut command = vec![spec.command.clone()];
            command.extend(spec.args.iter().cloned());
            entry.insert("type".into(), json!("local"));
            entry.insert("command".into(), json!(command));
            if !spec.env.is_empty() {
                entry.insert("environment".into(), json!(spec.env));
            }
        }
        "opencode" => {
            entry.insert("type".into(), json!("remote"));
            entry.insert("url".into(), json!(spec.url));
        }
        _ if stdio => {
            if tool == "claude" {
                entry.insert("type".into(), json!("stdio"));
            }
            entry.insert("command".into(), json!(spec.command));
            entry.insert("args".into(), json!(spec.args));
            if !spec.env.is_empty() {
                entry.insert("env".into(), json!(spec.env));
            }
        }
        _ => {
            entry.insert("type".into(), json!(spec.kind));
            entry.insert("url".into(), json!(spec.url));
        }
    }
    if !stdio && !spec.headers.is_empty() {
        entry.insert("headers".into(), json!(spec.headers));
    }
    if tool == "opencode" {
        entry.insert("enabled".into(), json!(true));
    }
}

fn section(tool: &str) -> &'static str {
    if tool == "opencode" {
        "mcp"
    } else {
        "mcpServers"
    }
}

fn document(raw: &str) -> Result<DocumentMut> {
    raw.parse()
        .map_err(|_| anyhow!("TOML 格式无效，原配置已保留"))
}

/// Every server a tool's settings text holds, and whether each is switched on.
fn servers_in(tool: &str, raw: &str) -> Result<Vec<(String, Spec, bool)>> {
    if tool != "codex" {
        let settings = adapters::parse(raw, false)?;
        return Ok(settings
            .get(section(tool))
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(name, entry)| {
                let (spec, on) = decode(tool, entry)?;
                Some((name.clone(), spec, on))
            })
            .collect());
    }
    let doc = document(raw)?;
    let Some(servers) = doc.get("mcp_servers").and_then(Item::as_table_like) else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for (name, item) in servers.iter() {
        let Some(entry) = item.as_table_like() else {
            continue;
        };
        let word = |key: &str| {
            entry
                .get(key)
                .and_then(Item::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let map = |key: &str| -> BTreeMap<String, String> {
            entry
                .get(key)
                .and_then(Item::as_table_like)
                .map(|map| {
                    map.iter()
                        .filter_map(|(key, value)| Some((key.to_string(), value.as_str()?.into())))
                        .collect()
                })
                .unwrap_or_default()
        };
        let spec = if !word("command").is_empty() {
            Spec {
                kind: "stdio".into(),
                command: word("command"),
                args: entry
                    .get("args")
                    .and_then(Item::as_array)
                    .map(|args| {
                        args.iter()
                            .filter_map(|arg| arg.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
                env: map("env"),
                ..Spec::default()
            }
        } else if !word("url").is_empty() {
            Spec {
                kind: "http".into(),
                url: word("url"),
                headers: map("http_headers"),
                ..Spec::default()
            }
        } else {
            continue;
        };
        let on = entry.get("enabled").and_then(Item::as_bool) != Some(false);
        found.push((name.to_string(), spec, on));
    }
    Ok(found)
}

fn inline(map: &BTreeMap<String, String>) -> Item {
    let mut table = InlineTable::new();
    for (key, text) in map {
        table.insert(key, text.as_str().into());
    }
    value(table)
}

/// Puts a server into a tool's settings text, or with no `spec` takes it out. Text that
/// does not hold the server comes back as it was.
fn put(tool: &str, raw: &str, name: &str, spec: Option<&Spec>) -> Result<String> {
    if tool != "codex" {
        let mut settings = adapters::parse(raw, false)?;
        let top = adapters::object(&mut settings)?;
        match spec {
            Some(spec) => {
                let servers = top.entry(section(tool)).or_insert_with(|| json!({}));
                if servers.is_null() {
                    *servers = json!({});
                }
                let servers = adapters::object(servers)?;
                let entry = servers.entry(name).or_insert_with(|| json!({}));
                if !entry.is_object() {
                    *entry = json!({});
                }
                encode(tool, spec, adapters::object(entry)?);
            }
            None => {
                let gone = top
                    .get_mut(section(tool))
                    .and_then(Value::as_object_mut)
                    .and_then(|servers| servers.shift_remove(name));
                if gone.is_none() {
                    return Ok(raw.to_string());
                }
            }
        }
        return adapters::print(&settings, false);
    }
    let mut doc = document(raw)?;
    let top = doc.as_table_mut();
    let Some(spec) = spec else {
        let Some(servers) = top.get_mut("mcp_servers").and_then(Item::as_table_like_mut) else {
            return Ok(raw.to_string());
        };
        if servers.remove(name).is_none() {
            return Ok(raw.to_string());
        }
        if servers.is_empty() {
            top.remove("mcp_servers");
        }
        return Ok(doc.to_string());
    };
    if spec.kind == "sse" {
        bail!("Codex 不支持 SSE 类型的 MCP 服务");
    }
    if !top.contains_key("mcp_servers") {
        let mut servers = Table::new();
        servers.set_implicit(true);
        top.insert("mcp_servers", Item::Table(servers));
    }
    let servers = top
        .get_mut("mcp_servers")
        .and_then(Item::as_table_mut)
        .context("TOML 配置结构不兼容")?;
    let mut entry = match servers.remove(name) {
        Some(Item::Table(entry)) => entry,
        _ => Table::new(),
    };
    for key in ["command", "args", "env", "url", "http_headers", "enabled"] {
        entry.remove(key);
    }
    if spec.kind == "stdio" {
        entry.insert("command", value(spec.command.as_str()));
        entry.insert(
            "args",
            value(spec.args.iter().map(String::as_str).collect::<Array>()),
        );
        if !spec.env.is_empty() {
            entry.insert("env", inline(&spec.env));
        }
    } else {
        entry.insert("url", value(spec.url.as_str()));
        if !spec.headers.is_empty() {
            entry.insert("http_headers", inline(&spec.headers));
        }
    }
    servers.insert(name, Item::Table(entry));
    Ok(doc.to_string())
}

fn live(home: &Path, tool: &str) -> Result<Vec<(String, Spec, bool)>> {
    let raw = files::read(&mcp_file(home, tool)?)?.unwrap_or_default();
    servers_in(tool, &raw)
}

/// Changes one server in one tool. Restore records that cover the file get the same change.
fn change(home: &Path, app: &Path, tool: &str, name: &str, spec: Option<&Spec>) -> Result<()> {
    files::amend(app, &mcp_file(home, tool)?, spec.is_some(), &|raw| {
        put(tool, raw, name, spec)
    })
}

/// The name dlazy's own MCP server (web search, web pages, images) is kept under.
const DLAZY: &str = "dlazy";

/// The settings `config` (a [`tools::Tool::config`]) keeps MCP servers in, when it has any.
pub fn dlazy_mcp_target(config: &str) -> Option<&'static str> {
    AGENTS.iter().copied().find(|agent| *agent == config)
}

fn dlazy_spec(base: &str, key: &str) -> Spec {
    Spec {
        kind: "http".into(),
        url: format!("{base}/v1/mcp"),
        headers: BTreeMap::from([("Authorization".to_string(), format!("Bearer {key}"))]),
        ..Spec::default()
    }
}

/// Adds dlazy's MCP server to `raw`. Codex gets a longer call limit, since a picture can
/// take minutes.
fn put_dlazy(tool: &str, raw: &str, spec: &Spec) -> Result<String> {
    let text = put(tool, raw, DLAZY, Some(spec))?;
    if tool != "codex" {
        return Ok(text);
    }
    let mut doc = document(&text)?;
    if let Some(entry) = doc
        .get_mut("mcp_servers")
        .and_then(|servers| servers.get_mut(DLAZY))
        .and_then(Item::as_table_mut)
    {
        entry.insert("tool_timeout_sec", value(300));
    }
    Ok(doc.to_string())
}

/// Removes dlazy's MCP server from `raw`, but only one that still points at `base`.
fn drop_dlazy(tool: &str, raw: &str, base: &str) -> Result<String> {
    let url = format!("{base}/v1/mcp");
    let ours = servers_in(tool, raw)?
        .iter()
        .any(|(name, spec, _)| name == DLAZY && spec.url == url);
    if ours {
        put(tool, raw, DLAZY, None)
    } else {
        Ok(raw.to_string())
    }
}

/// Turns dlazy's MCP server on with `key`, or off when `key` is `None`, in the tool that
/// reads `config`. Tools without MCP settings are left alone. Restore records covering the
/// file get the same change, so restoring the connection neither brings it back nor drops it.
pub fn dlazy_mcp(home: &Path, app: &Path, config: &str, base: &str, key: Option<&str>) -> Result<()> {
    let Some(tool) = dlazy_mcp_target(config) else {
        return Ok(());
    };
    let path = mcp_file(home, tool)?;
    match key {
        Some(key) => {
            let spec = dlazy_spec(base, key);
            files::amend(app, &path, true, &|raw| put_dlazy(tool, raw, &spec))
        }
        None => files::amend(app, &path, false, &|raw| drop_dlazy(tool, raw, base)),
    }
}

fn load_servers(app: &Path) -> Result<Shelf> {
    match files::read(&root(app).join(SERVERS))? {
        Some(raw) => serde_json::from_str(&raw).context("无法读取已保存的 MCP 服务"),
        None => Ok(Shelf::default()),
    }
}

fn store_servers(app: &Path, shelf: &Shelf) -> Result<()> {
    files::write(
        &root(app).join(SERVERS),
        Some(&serde_json::to_string_pretty(shelf)?),
    )
    .context("无法保存 MCP 服务")
}

fn agent(tool: &str) -> Result<&'static str> {
    AGENTS
        .iter()
        .copied()
        .find(|id| *id == tool)
        .context("这个工具不支持 MCP 服务")
}

pub fn mcp(home: &Path, app: &Path) -> Result<Mcp> {
    let shelf = load_servers(app)?;
    let mut servers: BTreeMap<String, Server> = shelf
        .servers
        .into_iter()
        .map(|(name, spec)| {
            let server = Server {
                name: name.clone(),
                spec,
                stored: true,
                tools: Vec::new(),
            };
            (name, server)
        })
        .collect();
    let mut readers = Vec::new();
    for tool in AGENTS {
        let path = mcp_file(home, tool)?;
        let found = live(home, tool);
        readers.push(Reader {
            tool,
            path: path.display().to_string(),
            error: found.as_ref().err().map(|error| format!("{error:#}")),
        });
        for (name, spec, on) in found.unwrap_or_default() {
            let server = servers.entry(name.clone()).or_insert(Server {
                name,
                spec,
                stored: false,
                tools: Vec::new(),
            });
            if on {
                server.tools.push(tool);
            }
        }
    }
    Ok(Mcp {
        servers: servers.into_values().collect(),
        tools: readers,
    })
}

fn named(name: &str) -> Result<()> {
    let fine = !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_'));
    if !fine {
        bail!("名称只能包含字母、数字、横线和下划线");
    }
    Ok(())
}

/// Adds a server to the library or changes one. Tools that have it switched on follow.
pub fn save_mcp(
    home: &Path,
    app: &Path,
    name: &str,
    spec: &Spec,
    previous: Option<&str>,
) -> Result<()> {
    named(name)?;
    spec.check()?;
    let mut shelf = load_servers(app)?;
    let old = previous.unwrap_or(name);
    let mut holders = Vec::new();
    for tool in AGENTS {
        let found = live(home, tool).unwrap_or_default();
        if previous != Some(name) && found.iter().any(|(other, ..)| other == name) {
            bail!("已有同名的 MCP 服务");
        }
        if previous.is_some() && found.iter().any(|(other, ..)| other == old) {
            holders.push(tool);
        }
    }
    if previous != Some(name) && shelf.servers.contains_key(name) {
        bail!("已有同名的 MCP 服务");
    }
    if spec.kind == "sse" && holders.contains(&"codex") {
        bail!("Codex 不支持 SSE 类型的 MCP 服务");
    }
    shelf.servers.remove(old);
    shelf.servers.insert(name.to_string(), spec.clone());
    store_servers(app, &shelf)?;
    for tool in holders {
        if old != name {
            change(home, app, tool, old, None)?;
        }
        change(home, app, tool, name, Some(spec))?;
    }
    Ok(())
}

/// Takes a server out of the library and out of every tool.
pub fn delete_mcp(home: &Path, app: &Path, name: &str) -> Result<()> {
    for tool in AGENTS {
        change(home, app, tool, name, None)?;
    }
    let mut shelf = load_servers(app)?;
    if shelf.servers.remove(name).is_some() {
        store_servers(app, &shelf)?;
    }
    Ok(())
}

/// Switches a server on or off in one tool. A server that only a tool knew is first kept
/// in the library, so switching it off does not lose it.
pub fn toggle_mcp(home: &Path, app: &Path, name: &str, tool: &str, on: bool) -> Result<()> {
    let tool = agent(tool)?;
    let mut shelf = load_servers(app)?;
    if !shelf.servers.contains_key(name) {
        let spec = std::iter::once(tool)
            .chain(AGENTS)
            .find_map(|id| {
                live(home, id)
                    .ok()?
                    .into_iter()
                    .find(|(other, ..)| other == name)
            })
            .map(|(_, spec, _)| spec)
            .context("没有找到这个 MCP 服务，请刷新后重试")?;
        shelf.servers.insert(name.to_string(), spec);
        store_servers(app, &shelf)?;
    }
    change(home, app, tool, name, on.then(|| &shelf.servers[name]))
}

/// Keeps every server the tools know in the library. Answers how many were new.
pub fn import_mcp(home: &Path, app: &Path) -> Result<usize> {
    let mut shelf = load_servers(app)?;
    let before = shelf.servers.len();
    for tool in AGENTS {
        for (name, spec, _) in live(home, tool).unwrap_or_default() {
            shelf.servers.entry(name).or_insert(spec);
        }
    }
    store_servers(app, &shelf)?;
    Ok(shelf.servers.len() - before)
}

// ───────────────────────────── Skills ─────────────────────────────

const SKILL: &str = "SKILL.md";
/// Marks a copy dlazy made where the system cannot link folders.
#[cfg(not(unix))]
const MARK: &str = ".dlazy-skill";

#[derive(Serialize)]
pub struct Skill {
    name: String,
    description: String,
    /// Kept in the library.
    stored: bool,
    /// Per place, in the order of `Skills::places`: `linked` when dlazy put it there,
    /// `own` when the tool has its own copy, `none` when it is absent.
    states: Vec<&'static str>,
}

#[derive(Serialize)]
pub struct Place {
    id: &'static str,
    path: String,
}

#[derive(Serialize)]
pub struct Skills {
    skills: Vec<Skill>,
    places: Vec<Place>,
    store: String,
}

fn shelf(app: &Path) -> PathBuf {
    root(app).join("skills")
}

fn place(home: &Path, id: &str) -> Result<PathBuf> {
    Ok(match id {
        "claude" => tools::dir(home, "CLAUDE_CONFIG_DIR", ".claude"),
        "codex" => tools::dir(home, "CODEX_HOME", ".codex"),
        "opencode" => adapters::opencode_dir(home),
        "agents" => home.join(".agents"),
        _ => bail!("这个工具不支持技能"),
    }
    .join("skills"))
}

/// A skill name is one folder name, never a path.
fn folder(name: &str) -> Result<()> {
    let mut parts = Path::new(name).components();
    let single = matches!(
        (parts.next(), parts.next()),
        (Some(std::path::Component::Normal(_)), None)
    );
    if !single || name.starts_with('.') || name.contains(['/', '\\']) || name.len() > 100 {
        bail!("技能名称无效");
    }
    Ok(())
}

fn described(text: &str) -> String {
    let text = text.trim_start_matches('\u{feff}');
    let Some(rest) = text.strip_prefix("---") else {
        return String::new();
    };
    let Some(end) = rest.find("\n---") else {
        return String::new();
    };
    serde_yaml::from_str::<Value>(&rest[..end])
        .ok()
        .and_then(|front| front.get("description")?.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn state(entry: &Path, kept: &Path) -> &'static str {
    match fs::symlink_metadata(entry) {
        Err(_) => "none",
        Ok(meta) if meta.file_type().is_symlink() => {
            if fs::read_link(entry).is_ok_and(|to| to == kept) {
                "linked"
            } else {
                "own"
            }
        }
        #[cfg(not(unix))]
        Ok(meta) if meta.is_dir() && entry.join(MARK).is_file() => "linked",
        Ok(_) => "own",
    }
}

fn names(folder: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().join(SKILL).is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.'))
        .collect();
    found.sort();
    found
}

pub fn skills(home: &Path, app: &Path) -> Result<Skills> {
    let kept = shelf(app);
    let places: Vec<(&'static str, PathBuf)> = SHELVES
        .iter()
        .map(|id| Ok((*id, place(home, id)?)))
        .collect::<Result<_>>()?;
    let mut sources: BTreeMap<String, PathBuf> = BTreeMap::new();
    for (_, path) in places.iter().rev() {
        for name in names(path) {
            sources.insert(name.clone(), path.join(name));
        }
    }
    let stored = names(&kept);
    for name in &stored {
        sources.insert(name.clone(), kept.join(name));
    }
    let skills = sources
        .into_iter()
        .map(|(name, source)| Skill {
            description: text(&source.join(SKILL))
                .map(|text| described(&text))
                .unwrap_or_default(),
            stored: stored.contains(&name),
            states: places
                .iter()
                .map(|(_, path)| state(&path.join(&name), &kept.join(&name)))
                .collect(),
            name,
        })
        .collect();
    Ok(Skills {
        skills,
        places: places
            .into_iter()
            .map(|(id, path)| Place {
                id,
                path: path.display().to_string(),
            })
            .collect(),
        store: kept.display().to_string(),
    })
}

/// The text of a skill, for reading it before deciding.
pub fn skill_text(home: &Path, app: &Path, name: &str) -> Result<String> {
    folder(name)?;
    std::iter::once(shelf(app))
        .chain(SHELVES.iter().filter_map(|id| place(home, id).ok()))
        .find_map(|path| text(&path.join(name).join(SKILL)))
        .context("没有找到这个技能，请刷新后重试")
}

fn link(kept: &Path, entry: &Path) -> Result<()> {
    if let Some(parent) = entry.parent() {
        fs::create_dir_all(parent)?;
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(kept, entry)?;
    #[cfg(not(unix))]
    {
        files::copy_all(kept, entry)?;
        fs::write(entry.join(MARK), "")?;
    }
    Ok(())
}

fn unlink(entry: &Path) -> Result<()> {
    if fs::symlink_metadata(entry)?.file_type().is_symlink() {
        // A link to a folder is a folder on Windows and a file elsewhere.
        fs::remove_file(entry).or_else(|_| fs::remove_dir(entry))?;
    } else {
        fs::remove_dir_all(entry)?;
    }
    Ok(())
}

/// Puts a skill from the library into one place, or takes it out again. A copy the tool
/// has by itself is never touched.
pub fn toggle_skill(home: &Path, app: &Path, name: &str, id: &str, on: bool) -> Result<()> {
    folder(name)?;
    let kept = shelf(app).join(name);
    let entry = place(home, id)?.join(name);
    match (state(&entry, &kept), on) {
        ("linked", true) | ("none", false) => Ok(()),
        ("none", true) => {
            if !kept.join(SKILL).is_file() {
                bail!("资源库里没有这个技能，请先导入");
            }
            link(&kept, &entry).context("无法把技能链接到工具")
        }
        ("linked", false) => unlink(&entry).context("无法从工具中移除技能"),
        (_, true) => bail!("这个工具里已有同名技能，请先导入资源库"),
        (_, false) => bail!("这个技能不是由 dlazy 放进去的，未作改动"),
    }
}

/// Moves a skill a tool has by itself into the library and links it back, so the tool
/// keeps it and the others can use it too.
pub fn import_skill(home: &Path, app: &Path, name: &str, id: &str) -> Result<()> {
    folder(name)?;
    let kept = shelf(app).join(name);
    let entry = place(home, id)?.join(name);
    if kept.exists() {
        bail!("资源库里已有同名技能");
    }
    if state(&entry, &kept) != "own" || !entry.join(SKILL).is_file() {
        bail!("没有找到这个技能，请刷新后重试");
    }
    fs::create_dir_all(shelf(app)).context("无法导入技能")?;
    if fs::symlink_metadata(&entry)?.file_type().is_symlink() {
        // Someone else's link stays theirs; the library takes a copy of what it points at.
        let source = fs::canonicalize(&entry).context("无法导入技能")?;
        return files::copy_all(&source, &kept)
            .inspect_err(|_| {
                let _ = fs::remove_dir_all(&kept);
            })
            .context("无法导入技能");
    }
    files::relocate(&entry, &kept).context("无法导入技能")?;
    if let Err(error) = link(&kept, &entry) {
        let _ = unlink(&entry);
        return match files::relocate(&kept, &entry) {
            Ok(()) => Err(error.context("无法导入技能")),
            Err(_) => Err(anyhow!("导入中断，技能已保存在 {}", kept.display())),
        };
    }
    Ok(())
}

pub fn create_skill(app: &Path, name: &str, description: &str, body: &str) -> Result<()> {
    let fine = !name.is_empty()
        && name.len() <= 64
        && !name.starts_with(['.', '-'])
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_' | '.'));
    if !fine {
        bail!("技能名称只能包含字母、数字、点、横线和下划线");
    }
    if description.trim().is_empty() {
        bail!("请填写技能说明");
    }
    let kept = shelf(app).join(name);
    if kept.exists() {
        bail!("资源库里已有同名技能");
    }
    let front = serde_yaml::to_string(&json!({ "name": name, "description": description.trim() }))?;
    let text = format!("---\n{front}---\n\n{}\n", body.trim());
    files::write(&kept.join(SKILL), Some(&text)).context("无法保存技能")
}

/// Rewrites the text of a skill in the library.
pub fn save_skill(app: &Path, name: &str, content: &str) -> Result<()> {
    folder(name)?;
    let file = shelf(app).join(name).join(SKILL);
    if !file.is_file() {
        bail!("资源库里没有这个技能，请先导入");
    }
    if content.trim().is_empty() || content.len() > 512 * 1024 {
        bail!("技能内容不能为空，也不能太长");
    }
    files::write(&file, Some(content)).context("无法保存技能")
}

/// Takes a skill out of every place dlazy linked it to and out of the library. The folder
/// is kept in the library's bin, not erased.
pub fn delete_skill(home: &Path, app: &Path, name: &str) -> Result<()> {
    folder(name)?;
    let kept = shelf(app).join(name);
    if !kept.is_dir() {
        bail!("资源库里没有这个技能，请先导入");
    }
    for id in SHELVES {
        let entry = place(home, id)?.join(name);
        if state(&entry, &kept) == "linked" {
            unlink(&entry).context("无法从工具中移除技能")?;
        }
    }
    let bin = root(app).join("trash");
    fs::create_dir_all(&bin).context("无法删除技能")?;
    files::relocate(&kept, &bin.join(format!("{name}-{}", now()))).context("无法删除技能")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stdio() -> Spec {
        Spec {
            kind: "stdio".into(),
            command: "npx".into(),
            args: vec!["-y".into(), "@acme/mcp".into()],
            env: BTreeMap::from([("TOKEN".to_string(), "t-1".to_string())]),
            ..Spec::default()
        }
    }

    fn remote(kind: &str) -> Spec {
        Spec {
            kind: kind.into(),
            url: "https://mcp.example.com/v1".into(),
            headers: BTreeMap::from([("Authorization".to_string(), "Bearer x".to_string())]),
            ..Spec::default()
        }
    }

    #[test]
    fn dlazy_server_is_added_and_only_its_own_is_removed() {
        let base = "https://api.dlazy.com";
        let spec = dlazy_spec(base, "sk-dl-test");
        for tool in AGENTS {
            let raw = put(tool, "", "other", Some(&remote("http"))).unwrap();
            let added = put_dlazy(tool, &raw, &spec).unwrap();
            let names: Vec<_> = servers_in(tool, &added).unwrap().into_iter().map(|s| s.0).collect();
            assert!(names.contains(&"dlazy".to_string()) && names.contains(&"other".to_string()), "{tool}");
            if tool == "codex" {
                assert!(added.contains("tool_timeout_sec = 300"));
            }
            let removed = drop_dlazy(tool, &added, base).unwrap();
            let names: Vec<_> = servers_in(tool, &removed).unwrap().into_iter().map(|s| s.0).collect();
            assert_eq!(names, vec!["other".to_string()], "{tool}");
            // A server the user pointed somewhere else under the same name stays.
            assert_eq!(drop_dlazy(tool, &added, "https://elsewhere.example").unwrap(), added);
        }
    }

    #[test]
    fn every_tool_reads_back_the_server_it_was_given() {
        for tool in AGENTS {
            for spec in [stdio(), remote("http")] {
                let text = put(tool, "", "acme", Some(&spec)).unwrap();
                assert_eq!(
                    servers_in(tool, &text).unwrap(),
                    [("acme".to_string(), spec.clone(), true)],
                    "{tool}"
                );
                let cleared = put(tool, &text, "acme", None).unwrap();
                assert!(servers_in(tool, &cleared).unwrap().is_empty(), "{tool}");
            }
        }
        // Claude tells SSE from HTTP; OpenCode works it out; Codex has none.
        let text = put("claude", "", "acme", Some(&remote("sse"))).unwrap();
        assert_eq!(servers_in("claude", &text).unwrap()[0].1, remote("sse"));
        assert!(put("codex", "", "acme", Some(&remote("sse"))).is_err());
    }

    #[test]
    fn the_rest_of_the_settings_stay_when_a_server_changes() {
        let claude = r#"{"numStartups": 3, "mcpServers": {"other": {"command": "a", "args": []}, "acme": {"command": "old", "timeout": 5}}, "theme": "dark"}"#;
        let next: Value =
            serde_json::from_str(&put("claude", claude, "acme", Some(&stdio())).unwrap()).unwrap();
        assert_eq!(next["numStartups"], 3);
        assert_eq!(next["theme"], "dark");
        assert_eq!(next["mcpServers"]["other"]["command"], "a");
        assert_eq!(next["mcpServers"]["acme"]["command"], "npx");
        assert_eq!(next["mcpServers"]["acme"]["timeout"], 5);
        let keys: Vec<_> = next.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["numStartups", "mcpServers", "theme"]);

        let codex = "# mine\nmodel = \"gpt-5\"\n\n[mcp_servers.other]\ncommand = \"a\"\n\n[mcp_servers.acme]\ncommand = \"old\"\nstartup_timeout_sec = 20\n\n[mcp_servers.acme.env]\nOLD = \"1\"\n";
        let next = put("codex", codex, "acme", Some(&stdio())).unwrap();
        assert!(next.starts_with("# mine\nmodel = \"gpt-5\"\n"), "{next}");
        assert!(next.contains("startup_timeout_sec = 20"), "{next}");
        assert!(!next.contains("OLD"), "{next}");
        let found = servers_in("codex", &next).unwrap();
        assert_eq!(found.len(), 2);
        assert!(found.contains(&("acme".to_string(), stdio(), true)));

        // Taking out a server that is not there changes nothing, not even the layout.
        assert_eq!(put("claude", claude, "missing", None).unwrap(), claude);
        assert_eq!(put("codex", codex, "missing", None).unwrap(), codex);
    }

    #[test]
    fn a_server_is_switched_on_and_off_per_tool() {
        let home = tempfile::tempdir().unwrap();
        let app = tempfile::tempdir().unwrap();
        let (home, app) = (home.path(), app.path());
        save_mcp(home, app, "acme", &stdio(), None).unwrap();
        assert!(save_mcp(home, app, "acme", &stdio(), None).is_err());
        assert!(save_mcp(home, app, "bad name", &stdio(), None).is_err());
        for tool in AGENTS {
            toggle_mcp(home, app, "acme", tool, true).unwrap();
        }
        let all = mcp(home, app).unwrap();
        assert_eq!(all.servers.len(), 1);
        assert_eq!(all.servers[0].tools, AGENTS);
        assert!(home.join(".claude.json").is_file());
        assert!(home.join(".codex/config.toml").is_file());

        // Renaming follows into the tools that use it.
        toggle_mcp(home, app, "acme", "opencode", false).unwrap();
        save_mcp(home, app, "acme2", &remote("http"), Some("acme")).unwrap();
        let all = mcp(home, app).unwrap();
        assert_eq!(all.servers.len(), 1);
        assert_eq!(all.servers[0].name, "acme2");
        assert_eq!(all.servers[0].spec, remote("http"));
        assert_eq!(all.servers[0].tools, ["claude", "codex"]);

        // A server only a tool knows is kept before it is switched off.
        files::write(
            &adapters::opencode_config(home),
            Some(r#"{"mcp": {"solo": {"type": "remote", "url": "https://solo.example.com"}}}"#),
        )
        .unwrap();
        toggle_mcp(home, app, "solo", "opencode", false).unwrap();
        let all = mcp(home, app).unwrap();
        let solo = all.servers.iter().find(|row| row.name == "solo").unwrap();
        assert!(solo.stored && solo.tools.is_empty());
        assert_eq!(solo.spec.kind, "http");

        delete_mcp(home, app, "acme2").unwrap();
        let all = mcp(home, app).unwrap();
        assert_eq!(all.servers.len(), 1);
        assert!(servers_in(
            "claude",
            &fs::read_to_string(home.join(".claude.json")).unwrap()
        )
        .unwrap()
        .is_empty());
    }

    #[test]
    fn instructions_are_written_and_the_old_text_is_kept() {
        let home = tempfile::tempdir().unwrap();
        let app = tempfile::tempdir().unwrap();
        let (home, app) = (home.path(), app.path());
        write_instruction(home, app, "claude", "first").unwrap();
        write_instruction(home, app, "claude", "second").unwrap();
        let all = prompts(home, app).unwrap();
        assert_eq!(all.targets[0].content, "second");
        assert!(all.targets[0].exists && !all.targets[1].exists);
        let kept: Vec<_> = fs::read_dir(app.join("library/backups"))
            .unwrap()
            .flatten()
            .collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(fs::read_to_string(kept[0].path()).unwrap(), "first");
        write_instruction(home, app, "claude", "  ").unwrap();
        assert!(!home.join(".claude/CLAUDE.md").exists());

        let saved = save_prompt(app, None, "Review", "Be strict.").unwrap();
        save_prompt(app, Some(&saved.id), "Review", "Be kind.").unwrap();
        assert!(save_prompt(app, Some("missing"), "x", "y").is_err());
        let all = prompts(home, app).unwrap();
        assert_eq!(all.prompts.len(), 1);
        assert_eq!(all.prompts[0].content, "Be kind.");
        delete_prompt(app, &saved.id).unwrap();
        assert!(prompts(home, app).unwrap().prompts.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_skill_is_kept_once_and_linked_into_tools() {
        let home = tempfile::tempdir().unwrap();
        let app = tempfile::tempdir().unwrap();
        let (home, app) = (home.path(), app.path());
        create_skill(app, "review", "Reviews: code", "Read the diff.").unwrap();
        assert!(create_skill(app, "review", "again", "").is_err());
        assert!(create_skill(app, "../up", "x", "").is_err());
        toggle_skill(home, app, "review", "claude", true).unwrap();
        toggle_skill(home, app, "review", "claude", true).unwrap();
        let linked = home.join(".claude/skills/review");
        assert!(fs::symlink_metadata(&linked)
            .unwrap()
            .file_type()
            .is_symlink());
        assert!(linked.join(SKILL).is_file());

        // A skill the tool has by itself is moved in and linked back.
        let own = home.join(".codex/skills/notes");
        files::write(
            &own.join(SKILL),
            Some("---\ndescription: Takes notes\n---\nbody"),
        )
        .unwrap();
        files::write(&own.join("extra/a.txt"), Some("a")).unwrap();
        assert!(toggle_skill(home, app, "notes", "claude", true).is_err());
        assert!(toggle_skill(home, app, "notes", "codex", false).is_err());
        import_skill(home, app, "notes", "codex").unwrap();
        assert!(fs::symlink_metadata(&own).unwrap().file_type().is_symlink());
        assert_eq!(fs::read_to_string(own.join("extra/a.txt")).unwrap(), "a");

        let all = skills(home, app).unwrap();
        let row = |name: &str| all.skills.iter().find(|row| row.name == name).unwrap();
        assert_eq!(row("review").description, "Reviews: code");
        assert_eq!(row("review").states, ["linked", "none", "none", "none"]);
        assert_eq!(row("notes").description, "Takes notes");
        assert_eq!(row("notes").states, ["none", "linked", "none", "none"]);
        assert!(row("notes").stored);
        assert!(skill_text(home, app, "notes").unwrap().ends_with("body"));

        toggle_skill(home, app, "review", "claude", false).unwrap();
        assert!(fs::symlink_metadata(&linked).is_err());
        assert!(app.join("library/skills/review").join(SKILL).is_file());

        delete_skill(home, app, "notes").unwrap();
        assert!(fs::symlink_metadata(&own).is_err());
        assert!(!app.join("library/skills/notes").exists());
        assert_eq!(fs::read_dir(app.join("library/trash")).unwrap().count(), 1);
        assert!(toggle_skill(home, app, "../../etc", "claude", true).is_err());
    }
}
