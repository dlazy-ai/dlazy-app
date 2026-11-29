//! Chat sessions that coding tools keep on this computer: listing, reading, searching, moving
//! to a local trash, and the token counts recorded in the same files.
//!
//! The file formats follow what cc-switch (MIT, Copyright (c) 2025 Jason Young) reads for
//! Claude Code, Codex CLI and Gemini CLI. Nothing here leaves the computer.
use crate::{files, tools};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{value::RawValue, Value};
use std::{
    collections::HashMap,
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, AtomicUsize, Ordering},
        Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};

/// Tokens one model used in one session during one hour.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Slice {
    /// Hours since 1970, so the window can group by its own time zone.
    pub hour: i64,
    pub model: String,
    /// Input that was not read from a cache.
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub requests: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Session {
    pub tool: String,
    pub id: String,
    pub title: String,
    /// The folder the session was started in. Empty when the tool did not record it.
    pub project: String,
    /// Milliseconds since 1970.
    pub created: i64,
    pub updated: i64,
    pub path: String,
    pub messages: u32,
    pub size: u64,
    pub model: String,
    pub usage: Vec<Slice>,
    /// A helper agent's file. Its usage is added to the session with the same id.
    #[serde(default)]
    pub child: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Message {
    /// `user` or `assistant`.
    pub role: &'static str,
    pub text: String,
    pub time: i64,
    /// Names of the tools the assistant called in this message.
    pub tools: Vec<String>,
}

#[derive(Serialize)]
pub struct Transcript {
    pub messages: Vec<Message>,
    /// The session is longer than what is returned.
    pub truncated: bool,
}

#[derive(Debug, Serialize)]
pub struct Hit {
    pub path: String,
    pub before: String,
    pub found: String,
    pub after: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Trashed {
    pub key: String,
    pub tool: String,
    pub id: String,
    pub title: String,
    pub project: String,
    pub original: String,
    pub deleted: i64,
    pub size: u64,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Claude,
    ClaudeAgent,
    Codex,
    Gemini,
}

impl Kind {
    fn of(tool: &str) -> Result<Self> {
        Ok(match tool {
            "claude" => Kind::Claude,
            "codex" => Kind::Codex,
            "gemini" => Kind::Gemini,
            _ => bail!("暂不支持读取这个工具的会话"),
        })
    }
}

pub fn tool_name(tool: &str) -> &'static str {
    match tool {
        "claude" => "Claude Code",
        "codex" => "Codex CLI",
        "gemini" => "Gemini CLI",
        _ => "",
    }
}

struct Found {
    kind: Kind,
    path: PathBuf,
    modified: u64,
    size: u64,
}

const MESSAGE_LIMIT: usize = 3000;
const TEXT_LIMIT: usize = 20_000;
const TITLE_LIMIT: usize = 80;

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Milliseconds since 1970 of an RFC 3339 time such as `2026-11-29T08:00:00.123Z`.
fn instant(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    if b.len() < 19
        || !b[..19].is_ascii()
        || b[4] != b'-'
        || b[7] != b'-'
        || !matches!(b[10], b'T' | b't' | b' ')
        || b[13] != b':'
        || b[16] != b':'
    {
        return None;
    }
    let num = |from: usize, to: usize| -> Option<i64> {
        let part = &text[from..to];
        part.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    };
    let (year, month, day, hour, minute, second) = (
        num(0, 4)?,
        num(5, 7)?,
        num(8, 10)?,
        num(11, 13)?,
        num(14, 16)?,
        num(17, 19)?,
    );
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let mut rest = &text[19..];
    let mut millis = 0;
    if let Some(fraction) = rest.strip_prefix('.') {
        let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
        for (index, digit) in fraction.bytes().take(digits.min(3)).enumerate() {
            millis += i64::from(digit - b'0') * [100, 10, 1][index];
        }
        rest = &fraction[digits..];
    }
    let offset = match rest.as_bytes() {
        [] | [b'Z' | b'z'] => 0,
        [sign @ (b'+' | b'-'), zone @ ..] if zone.is_ascii() && zone.len() >= 4 => {
            let zone = &rest[1..];
            let minutes =
                zone[..2].parse::<i64>().ok()? * 60 + zone[zone.len() - 2..].parse::<i64>().ok()?;
            if *sign == b'-' {
                -minutes
            } else {
                minutes
            }
        }
        _ => return None,
    };
    Some(
        (days(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second - offset * 60) * 1000
            + millis,
    )
}

/// Days since 1970-01-01 in the Gregorian calendar.
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// `2026-11-29 08:00 UTC`.
fn stamp(millis: i64) -> String {
    let seconds = millis.div_euclid(1000);
    let (date, clock) = (
        seconds.div_euclid(86_400) + 719_468,
        seconds.rem_euclid(86_400),
    );
    let era = date.div_euclid(146_097);
    let of_era = date - era * 146_097;
    let of_year_base = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * of_year_base + of_year_base / 4 - of_year_base / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = of_year_base + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        clock / 3600,
        clock % 3600 / 60
    )
}

/// A string, or nothing when the value has another type. One odd field must not hide a line.
fn text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(deserializer)? {
        Value::String(text) => Some(text),
        _ => None,
    })
}

fn flag<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    Ok(Value::deserialize(deserializer)? == Value::Bool(true))
}

fn count<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    Ok(Value::deserialize(deserializer)?.as_u64().unwrap_or(0))
}

#[derive(Deserialize)]
struct Block {
    #[serde(default, deserialize_with = "text", rename = "type")]
    kind: Option<String>,
    #[serde(default, deserialize_with = "text")]
    text: Option<String>,
    #[serde(default, deserialize_with = "text")]
    name: Option<String>,
}

/// The readable text of a message body and the names of the tools it calls.
fn body(content: &RawValue) -> (String, Vec<String>) {
    let raw = content.get().trim_start();
    if raw.starts_with('"') {
        return (serde_json::from_str(raw).unwrap_or_default(), Vec::new());
    }
    let mut parts = Vec::new();
    let mut calls = Vec::new();
    for block in serde_json::from_str::<Vec<Block>>(raw).unwrap_or_default() {
        match block.kind.as_deref() {
            Some("text" | "input_text" | "output_text") => {
                parts.extend(block.text.filter(|text| !text.trim().is_empty()))
            }
            Some("tool_use") => calls.extend(block.name),
            _ => {}
        }
    }
    (parts.join("\n\n"), calls)
}

/// Text the person typed, as opposed to what the tool put into the conversation for them.
fn typed(text: &str) -> bool {
    let text = text.trim_start();
    !text.is_empty()
        && !text.starts_with('<')
        && !text.starts_with("Caveat:")
        && !text.starts_with("[Request interrupted")
}

/// Blocks a tool adds in the person's name. They are left out when a session is shown.
fn injected(text: &str) -> bool {
    let text = text.trim_start();
    [
        "<system-reminder>",
        "<local-command-",
        "<command-name>",
        "<command-message>",
        "<task-notification>",
        "<bash-",
        "<user-prompt-submit-hook>",
        "<environment_context>",
        "<user_instructions>",
        "<permissions instructions>",
        "<turn_aborted>",
        "Caveat: The messages below",
    ]
    .iter()
    .any(|start| text.starts_with(start))
}

fn clip(text: &str, limit: usize) -> String {
    match text.char_indices().nth(limit) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

fn headline(text: &str) -> String {
    clip(
        &text.split_whitespace().collect::<Vec<_>>().join(" "),
        TITLE_LIMIT,
    )
}

fn base_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[derive(Default)]
struct Tally {
    slices: HashMap<(i64, String), Slice>,
}

impl Tally {
    fn add(
        &mut self,
        time: i64,
        model: &str,
        input: u64,
        output: u64,
        cache_read: u64,
        cache_write: u64,
    ) {
        if input + output + cache_read + cache_write == 0 {
            return;
        }
        let hour = time.div_euclid(3_600_000);
        let slice = self
            .slices
            .entry((hour, model.to_owned()))
            .or_insert_with(|| Slice {
                hour,
                model: model.to_owned(),
                ..Slice::default()
            });
        slice.input += input;
        slice.output += output;
        slice.cache_read += cache_read;
        slice.cache_write += cache_write;
        slice.requests += 1;
    }
    fn done(self) -> Vec<Slice> {
        let mut slices: Vec<Slice> = self.slices.into_values().collect();
        slices.sort_by(|a, b| (a.hour, &a.model).cmp(&(b.hour, &b.model)));
        slices
    }
}

/// Calls `line` with every line of a file. A line that is still being written is skipped.
fn lines(path: &Path, mut line: impl FnMut(&[u8]) -> bool) -> Result<()> {
    let mut reader = BufReader::with_capacity(1 << 16, fs::File::open(path)?);
    let mut buffer = Vec::new();
    loop {
        buffer.clear();
        if reader.read_until(b'\n', &mut buffer)? == 0 {
            return Ok(());
        }
        if buffer.len() > 2 && !line(&buffer) {
            return Ok(());
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Claude Code: ~/.claude/projects/<folder>/<session id>.jsonl

#[derive(Deserialize)]
struct ClaudeLine<'a> {
    #[serde(default, deserialize_with = "text", rename = "type")]
    kind: Option<String>,
    #[serde(borrow, default)]
    message: Option<&'a RawValue>,
    #[serde(default, deserialize_with = "text")]
    timestamp: Option<String>,
    #[serde(default, deserialize_with = "text")]
    cwd: Option<String>,
    #[serde(default, deserialize_with = "flag", rename = "isSidechain")]
    sidechain: bool,
    #[serde(default, deserialize_with = "flag", rename = "isMeta")]
    meta: bool,
    #[serde(default, deserialize_with = "flag", rename = "isCompactSummary")]
    compact: bool,
    #[serde(default, deserialize_with = "text", rename = "customTitle")]
    custom_title: Option<String>,
    #[serde(default, deserialize_with = "text")]
    summary: Option<String>,
}

#[derive(Deserialize)]
struct ClaudeMessage<'a> {
    #[serde(default, deserialize_with = "text")]
    id: Option<String>,
    #[serde(default, deserialize_with = "text")]
    model: Option<String>,
    #[serde(borrow, default)]
    content: Option<&'a RawValue>,
    #[serde(default)]
    usage: Option<ClaudeUsage>,
}

#[derive(Deserialize)]
struct ClaudeUsage {
    #[serde(default, deserialize_with = "count")]
    input_tokens: u64,
    #[serde(default, deserialize_with = "count")]
    output_tokens: u64,
    #[serde(default, deserialize_with = "count")]
    cache_read_input_tokens: u64,
    #[serde(default, deserialize_with = "count")]
    cache_creation_input_tokens: u64,
}

/// Lines such as request snapshots are large and carry nothing a session list needs.
fn claude_line(raw: &[u8]) -> Option<ClaudeLine<'_>> {
    if let Some(rest) = raw.strip_prefix(b"{\"type\":\"") {
        if ![
            &b"user\""[..],
            b"assistant\"",
            b"custom-title\"",
            b"summary\"",
        ]
        .iter()
        .any(|kind| rest.starts_with(kind))
        {
            return None;
        }
    }
    serde_json::from_slice(raw).ok()
}

fn scan_claude(path: &Path, agent: bool) -> Result<Option<Session>> {
    let id = if agent {
        path.parent()
            .and_then(Path::parent)
            .and_then(Path::file_name)
    } else {
        path.file_stem()
    }
    .map(|name| name.to_string_lossy().into_owned())
    .unwrap_or_default();
    let (mut custom, mut summary, mut first, mut project, mut model) =
        (None, None, None::<String>, String::new(), String::new());
    let (mut created, mut updated, mut messages) = (i64::MAX, 0, 0u32);
    // A reply is written several times while it streams. The last copy has the final counts.
    let mut replies: HashMap<String, (i64, String, ClaudeUsage)> = HashMap::new();
    let mut tally = Tally::default();
    lines(path, |raw| {
        let Some(line) = claude_line(raw) else {
            return true;
        };
        let time = line.timestamp.as_deref().and_then(instant);
        match line.kind.as_deref() {
            Some("custom-title") => {
                custom = line.custom_title.filter(|title| !title.trim().is_empty())
            }
            Some("summary") => summary = summary.take().or(line.summary),
            Some(kind @ ("user" | "assistant")) => {
                if let Some(time) = time {
                    created = created.min(time);
                    updated = updated.max(time);
                }
                if project.is_empty() {
                    project = line.cwd.unwrap_or_default();
                }
                let Some(message) = line
                    .message
                    .and_then(|raw| serde_json::from_str::<ClaudeMessage>(raw.get()).ok())
                else {
                    return true;
                };
                if kind == "user" {
                    if !line.sidechain && !line.meta && !line.compact {
                        let text = message
                            .content
                            .map(|content| body(content).0)
                            .unwrap_or_default();
                        if typed(&text) {
                            messages += 1;
                            first.get_or_insert_with(|| headline(&text));
                        }
                    }
                    return true;
                }
                let name = message.model.unwrap_or_default();
                if name == "<synthetic>" {
                    return true;
                }
                if !name.is_empty() {
                    model.clone_from(&name);
                }
                let key = message.id.unwrap_or_default();
                if !line.sidechain && !replies.contains_key(&key) {
                    messages += 1;
                }
                if let Some(usage) = message.usage {
                    let time = time.unwrap_or(updated);
                    if key.is_empty() {
                        tally.add(
                            time,
                            &name,
                            usage.input_tokens,
                            usage.output_tokens,
                            usage.cache_read_input_tokens,
                            usage.cache_creation_input_tokens,
                        );
                    } else {
                        replies.insert(key, (time, name, usage));
                    }
                }
            }
            _ => {}
        }
        true
    })?;
    for (time, name, usage) in replies.into_values() {
        tally.add(
            time,
            &name,
            usage.input_tokens,
            usage.output_tokens,
            usage.cache_read_input_tokens,
            usage.cache_creation_input_tokens,
        );
    }
    let usage = tally.done();
    if id.is_empty() || (messages == 0 && usage.is_empty()) || (!agent && messages == 0) {
        return Ok(None);
    }
    let title = custom
        .or(first)
        .or(summary.map(|text| headline(&text)))
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| base_name(&project));
    Ok(Some(Session {
        tool: "claude".into(),
        title: if title.is_empty() {
            id.clone()
        } else {
            headline(&title)
        },
        id,
        project,
        created: if created == i64::MAX {
            updated
        } else {
            created
        },
        updated,
        path: path.to_string_lossy().into_owned(),
        messages,
        model,
        usage,
        child: agent,
        size: 0,
    }))
}

// ---------------------------------------------------------------------------------------------
// Codex CLI: ~/.codex/sessions/YYYY/MM/DD/rollout-<time>-<id>.jsonl

#[derive(Deserialize)]
struct CodexLine<'a> {
    #[serde(default, deserialize_with = "text")]
    timestamp: Option<String>,
    #[serde(default, deserialize_with = "text", rename = "type")]
    kind: Option<String>,
    #[serde(borrow, default)]
    payload: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct CodexPayload<'a> {
    #[serde(default, deserialize_with = "text", rename = "type")]
    kind: Option<String>,
    #[serde(default, deserialize_with = "text")]
    id: Option<String>,
    #[serde(default, deserialize_with = "text")]
    cwd: Option<String>,
    #[serde(default, deserialize_with = "text")]
    timestamp: Option<String>,
    #[serde(default, deserialize_with = "text")]
    model: Option<String>,
    #[serde(default, deserialize_with = "text")]
    role: Option<String>,
    #[serde(default, deserialize_with = "text")]
    name: Option<String>,
    #[serde(borrow, default)]
    content: Option<&'a RawValue>,
    #[serde(borrow, default)]
    info: Option<&'a RawValue>,
    #[serde(borrow, default)]
    thread_settings: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct CodexInfo {
    total_token_usage: Option<CodexTokens>,
}

#[derive(Clone, Copy, Default, Deserialize)]
struct CodexTokens {
    #[serde(default, deserialize_with = "count")]
    input_tokens: u64,
    #[serde(default, deserialize_with = "count")]
    cached_input_tokens: u64,
    #[serde(default, deserialize_with = "count")]
    output_tokens: u64,
    #[serde(default, deserialize_with = "count")]
    total_tokens: u64,
}

fn codex_line(raw: &[u8]) -> Option<(Option<i64>, String, CodexPayload<'_>)> {
    let line: CodexLine = serde_json::from_slice(raw).ok()?;
    let payload = serde_json::from_str(line.payload?.get()).ok()?;
    Some((
        line.timestamp.as_deref().and_then(instant),
        line.kind?,
        payload,
    ))
}

fn scan_codex(path: &Path) -> Result<Option<Session>> {
    let stem = path
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    // The file name ends with the session id.
    let mut id = stem
        .char_indices()
        .rev()
        .nth(35)
        .map(|(at, _)| stem[at..].to_owned())
        .filter(|tail| tail.split('-').count() == 5)
        .unwrap_or_default();
    let (mut first, mut project, mut model) = (None::<String>, String::new(), String::new());
    let (mut created, mut updated, mut messages) = (i64::MAX, 0, 0u32);
    let mut previous = None::<CodexTokens>;
    let mut tally = Tally::default();
    lines(path, |raw| {
        let Some((time, kind, payload)) = codex_line(raw) else {
            return true;
        };
        if let Some(time) = time {
            created = created.min(time);
            updated = updated.max(time);
        }
        match (kind.as_str(), payload.kind.as_deref()) {
            ("session_meta", _) => {
                id = payload.id.unwrap_or(std::mem::take(&mut id));
                project = payload.cwd.unwrap_or(std::mem::take(&mut project));
                if let Some(time) = payload.timestamp.as_deref().and_then(instant) {
                    created = created.min(time);
                }
            }
            ("turn_context", _) => {
                model = payload.model.unwrap_or(std::mem::take(&mut model));
                if project.is_empty() {
                    project = payload.cwd.unwrap_or_default();
                }
            }
            ("event_msg", Some("thread_settings_applied")) => {
                let name = payload
                    .thread_settings
                    .and_then(|raw| serde_json::from_str::<Value>(raw.get()).ok())
                    .and_then(|settings| settings["model"].as_str().map(str::to_owned));
                model = name.unwrap_or(std::mem::take(&mut model));
            }
            ("event_msg", Some("token_count")) => {
                let Some(total) = payload
                    .info
                    .and_then(|raw| serde_json::from_str::<CodexInfo>(raw.get()).ok())
                    .and_then(|info| info.total_token_usage)
                else {
                    return true;
                };
                // The file records running totals. A smaller total means the count started over.
                let base = previous
                    .filter(|before| before.total_tokens <= total.total_tokens)
                    .unwrap_or_default();
                previous = Some(total);
                let input = total.input_tokens.saturating_sub(base.input_tokens);
                let cached = total
                    .cached_input_tokens
                    .saturating_sub(base.cached_input_tokens)
                    .min(input);
                tally.add(
                    time.unwrap_or(updated),
                    &model,
                    input - cached,
                    total.output_tokens.saturating_sub(base.output_tokens),
                    cached,
                    0,
                );
            }
            ("response_item", Some("message")) => match payload.role.as_deref() {
                Some("user") => {
                    let text = payload
                        .content
                        .map(|content| body(content).0)
                        .unwrap_or_default();
                    if typed(&text) {
                        messages += 1;
                        first.get_or_insert_with(|| headline(&text));
                    }
                }
                Some("assistant") => messages += 1,
                _ => {}
            },
            _ => {}
        }
        true
    })?;
    if id.is_empty() || messages == 0 {
        return Ok(None);
    }
    Ok(Some(Session {
        tool: "codex".into(),
        title: first.unwrap_or_else(|| base_name(&project)),
        id,
        project,
        created: if created == i64::MAX {
            updated
        } else {
            created
        },
        updated,
        path: path.to_string_lossy().into_owned(),
        messages,
        model,
        usage: tally.done(),
        child: false,
        size: 0,
    }))
}

// ---------------------------------------------------------------------------------------------
// Gemini CLI: ~/.gemini/tmp/<project>/chats/session-*.json or .jsonl

/// The session's own fields and its messages, after replaying edits recorded in a `.jsonl` file.
fn gemini_load(path: &Path) -> Result<(Value, Vec<Value>)> {
    let raw = fs::read(path)?;
    if path
        .extension()
        .is_some_and(|extension| extension == "json")
    {
        let mut root: Value = serde_json::from_slice(&raw)?;
        let messages = root["messages"]
            .take()
            .as_array()
            .cloned()
            .unwrap_or_default();
        return Ok((root, messages));
    }
    let (mut meta, mut messages) = (serde_json::Map::new(), Vec::<Value>::new());
    for line in raw.split(|byte| *byte == b'\n') {
        let Ok(Value::Object(mut entry)) = serde_json::from_slice::<Value>(line) else {
            continue;
        };
        if let Some(Value::Object(set)) = entry.remove("$set") {
            for (key, value) in set {
                if key == "messages" {
                    messages = value.as_array().cloned().unwrap_or_default();
                } else {
                    meta.insert(key, value);
                }
            }
        } else if let Some(target) = entry.get("$rewindTo") {
            match messages.iter().position(|message| &message["id"] == target) {
                Some(at) => messages.truncate(at),
                None => messages.clear(),
            }
        } else if entry.get("id").is_some_and(Value::is_string) && !entry.contains_key("sessionId")
        {
            let entry = Value::Object(entry);
            match messages
                .iter_mut()
                .find(|message| message["id"] == entry["id"])
            {
                Some(old) => *old = entry,
                None => messages.push(entry),
            }
        } else if entry.contains_key("sessionId") {
            meta.extend(entry);
        }
    }
    Ok((Value::Object(meta), messages))
}

fn gemini_text(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|part| part["text"].as_str().or(part.as_str()))
            .collect::<Vec<_>>()
            .join("\n\n"),
        _ => content["text"].as_str().unwrap_or_default().to_owned(),
    }
}

fn scan_gemini(path: &Path) -> Result<Option<Session>> {
    let (meta, entries) = gemini_load(path)?;
    let Some(id) = meta["sessionId"].as_str().filter(|id| !id.is_empty()) else {
        return Ok(None);
    };
    let (mut first, mut model, mut messages, mut last) = (None::<String>, String::new(), 0u32, 0);
    let mut tally = Tally::default();
    for entry in &entries {
        let time = entry["timestamp"].as_str().and_then(instant);
        last = last.max(time.unwrap_or(0));
        match entry["type"].as_str() {
            Some("user") => {
                let text = gemini_text(&entry["content"]);
                if typed(&text) {
                    messages += 1;
                    first.get_or_insert_with(|| headline(&text));
                }
            }
            Some("gemini") => {
                messages += 1;
                if let Some(name) = entry["model"].as_str() {
                    model = name.to_owned();
                }
                let tokens = |name: &str| entry["tokens"][name].as_u64().unwrap_or(0);
                let cached = tokens("cached").min(tokens("input"));
                tally.add(
                    time.unwrap_or(last),
                    &model,
                    tokens("input") - cached,
                    tokens("output") + tokens("thoughts"),
                    cached,
                    0,
                );
            }
            _ => {}
        }
    }
    if messages == 0 {
        return Ok(None);
    }
    let project = path
        .parent()
        .and_then(Path::parent)
        .and_then(|folder| fs::read_to_string(folder.join(".project_root")).ok())
        .map(|text| text.trim().to_owned())
        .unwrap_or_default();
    let created = meta["startTime"].as_str().and_then(instant);
    let updated = meta["lastUpdated"]
        .as_str()
        .and_then(instant)
        .unwrap_or(last);
    Ok(Some(Session {
        tool: "gemini".into(),
        id: id.to_owned(),
        title: first.unwrap_or_else(|| base_name(&project)),
        project,
        created: created.unwrap_or(updated),
        updated,
        path: path.to_string_lossy().into_owned(),
        messages,
        model,
        usage: tally.done(),
        child: false,
        size: 0,
    }))
}

// ---------------------------------------------------------------------------------------------
// Finding the files and remembering what was read from them

fn roots(home: &Path) -> [PathBuf; 3] {
    [
        tools::dir(home, "CLAUDE_CONFIG_DIR", ".claude").join("projects"),
        tools::dir(home, "CODEX_HOME", ".codex").join("sessions"),
        tools::dir(home, "GEMINI_CLI_HOME", ".")
            .join(".gemini")
            .join("tmp"),
    ]
}

fn entries(folder: &Path) -> Vec<fs::DirEntry> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .collect()
}

fn ends(path: &Path, extension: &str) -> bool {
    path.extension().is_some_and(|found| found == extension)
}

fn found(kind: Kind, path: PathBuf, list: &mut Vec<Found>) {
    let Ok(meta) = fs::metadata(&path) else {
        return;
    };
    if !meta.is_file() {
        return;
    }
    let modified = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64);
    list.push(Found {
        kind,
        path,
        modified,
        size: meta.len(),
    });
}

fn find(home: &Path) -> Vec<Found> {
    let [claude, codex, gemini] = roots(home);
    let mut list = Vec::new();
    for project in entries(&claude) {
        for entry in entries(&project.path()) {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if ends(&path, "jsonl") {
                if !name.starts_with("agent-") {
                    found(Kind::Claude, path, &mut list);
                }
            } else {
                for agent in entries(&path.join("subagents")) {
                    if ends(&agent.path(), "jsonl") {
                        found(Kind::ClaudeAgent, agent.path(), &mut list);
                    }
                }
            }
        }
    }
    let mut folders = vec![(codex, 0)];
    while let Some((folder, depth)) = folders.pop() {
        for entry in entries(&folder) {
            let path = entry.path();
            if ends(&path, "jsonl") {
                if entry.file_name().to_string_lossy().starts_with("rollout-") {
                    found(Kind::Codex, path, &mut list);
                }
            } else if depth < 3 && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push((path, depth + 1));
            }
        }
    }
    for project in entries(&gemini) {
        for entry in entries(&project.path().join("chats")) {
            let path = entry.path();
            if !entry.file_name().to_string_lossy().starts_with("session-") {
                continue;
            }
            // A session that was moved to the newer format keeps its old file beside it.
            if ends(&path, "jsonl")
                || (ends(&path, "json") && !path.with_extension("jsonl").is_file())
            {
                found(Kind::Gemini, path, &mut list);
            }
        }
    }
    list
}

fn read(file: &Found) -> Option<Session> {
    let session = match file.kind {
        Kind::Claude => scan_claude(&file.path, false),
        Kind::ClaudeAgent => scan_claude(&file.path, true),
        Kind::Codex => scan_codex(&file.path),
        Kind::Gemini => scan_gemini(&file.path),
    };
    session.ok().flatten().map(|mut session| {
        session.size = file.size;
        session
    })
}

/// Runs `work` over the items on several threads and returns the results in order.
fn parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism()
        .map_or(4, usize::from)
        .clamp(1, 8)
        .min(items.len().max(1));
    let (next, results) = (
        AtomicUsize::new(0),
        Mutex::new(Vec::with_capacity(items.len())),
    );
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(index) else { break };
                let result = work(item);
                results.lock().expect("results lock").push((index, result));
            });
        }
    });
    let mut results = results.into_inner().expect("results lock");
    results.sort_by_key(|(index, _)| *index);
    results.into_iter().map(|(_, result)| result).collect()
}

#[derive(Clone, Serialize, Deserialize)]
struct Cached {
    modified: u64,
    size: u64,
    session: Option<Session>,
}

#[derive(Default, Serialize, Deserialize)]
struct Store {
    version: u32,
    files: HashMap<String, Cached>,
}

/// Raised whenever what is read from a session file changes, so old results are read again.
const VERSION: u32 = 1;
const CACHE_FILE: &str = "sessions-cache.json";
/// What was read, for each folder the results are saved in. The app only ever uses one.
static CACHE: Mutex<Option<HashMap<PathBuf, Store>>> = Mutex::new(None);

fn with_cache<R>(dir: &Path, work: impl FnOnce(&mut Store) -> R) -> R {
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let store = cache
        .get_or_insert_with(HashMap::new)
        .entry(dir.to_owned())
        .or_insert_with(|| {
            fs::read(dir.join(CACHE_FILE))
                .ok()
                .and_then(|raw| serde_json::from_slice::<Store>(&raw).ok())
                .filter(|store| store.version == VERSION)
                .unwrap_or_else(|| Store {
                    version: VERSION,
                    files: HashMap::new(),
                })
        });
    work(store)
}

/// Every session on this computer, newest first. Files that did not change since the last call
/// are not read again.
pub fn scan(home: &Path, dir: &Path) -> Result<Vec<Session>> {
    let files = find(home);
    let known = with_cache(dir, |store| store.files.clone());
    let key = |file: &Found| file.path.to_string_lossy().into_owned();
    let stale: Vec<&Found> = files
        .iter()
        .filter(|file| {
            !known
                .get(&key(file))
                .is_some_and(|old| old.modified == file.modified && old.size == file.size)
        })
        .collect();
    let fresh = parallel(&stale, |file| read(file));
    let changed = !stale.is_empty() || known.len() != files.len();
    let mut current = HashMap::with_capacity(files.len());
    let mut fresh: HashMap<String, Option<Session>> =
        stale.iter().map(|file| key(file)).zip(fresh).collect();
    for file in &files {
        let key = key(file);
        let session = match fresh.remove(&key) {
            Some(session) => session,
            None => known.get(&key).and_then(|old| old.session.clone()),
        };
        current.insert(
            key,
            Cached {
                modified: file.modified,
                size: file.size,
                session,
            },
        );
    }
    let (mut sessions, mut agents) = (Vec::new(), Vec::new());
    for cached in current.values() {
        match &cached.session {
            Some(session) if session.child => agents.push(session),
            Some(session) => sessions.push(session.clone()),
            None => {}
        }
    }
    let index: HashMap<(String, String), usize> = sessions
        .iter()
        .enumerate()
        .map(|(at, session)| ((session.tool.clone(), session.id.clone()), at))
        .collect();
    for agent in agents {
        if let Some(at) = index.get(&(agent.tool.clone(), agent.id.clone())) {
            sessions[*at].usage.extend(agent.usage.iter().cloned());
        }
    }
    sessions.sort_by(|a, b| b.updated.cmp(&a.updated).then_with(|| a.path.cmp(&b.path)));
    if changed {
        let store = Store {
            version: VERSION,
            files: current,
        };
        // The list is still right when it cannot be saved. It is only slower to build next time.
        let _ = serde_json::to_string(&store)
            .map_err(anyhow::Error::from)
            .and_then(|text| files::write(&dir.join(CACHE_FILE), Some(&text)));
        with_cache(dir, |cache| *cache = store);
    }
    Ok(sessions)
}

/// The session a window asked about. Only files found by `scan` are accepted, so a path from
/// the window can never point outside the tools' session folders.
fn known(dir: &Path, tool: &str, path: &str) -> Result<(Kind, Session)> {
    let kind = Kind::of(tool)?;
    let session = with_cache(dir, |store| {
        store
            .files
            .get(path)
            .and_then(|cached| cached.session.clone())
    });
    let session = session
        .filter(|session| !session.child && session.tool == tool)
        .context("没有找到这个会话，请刷新列表后重试")?;
    Ok((kind, session))
}

// ---------------------------------------------------------------------------------------------
// Reading and searching messages

/// Calls `each` with the messages of a session file, in order, until it returns `false`.
/// `wanted` is asked about each raw line first, to skip lines without decoding them.
fn replay(
    kind: Kind,
    path: &Path,
    wanted: &dyn Fn(&[u8]) -> bool,
    each: &mut dyn FnMut(Option<String>, Message) -> bool,
) -> Result<()> {
    match kind {
        Kind::Claude | Kind::ClaudeAgent => lines(path, |raw| {
            if !wanted(raw) {
                return true;
            }
            let Some(line) = claude_line(raw) else {
                return true;
            };
            let role = match line.kind.as_deref() {
                Some("user") => "user",
                Some("assistant") => "assistant",
                _ => return true,
            };
            if line.sidechain || line.meta || line.compact {
                return true;
            }
            let Some(message) = line
                .message
                .and_then(|raw| serde_json::from_str::<ClaudeMessage>(raw.get()).ok())
            else {
                return true;
            };
            let (text, calls) = message.content.map(body).unwrap_or_default();
            if (role == "user" && (text.trim().is_empty() || injected(&text)))
                || (text.trim().is_empty() && calls.is_empty())
            {
                return true;
            }
            let time = line.timestamp.as_deref().and_then(instant).unwrap_or(0);
            each(
                message.id.filter(|_| role == "assistant"),
                Message {
                    role,
                    text,
                    time,
                    tools: calls,
                },
            )
        }),
        Kind::Codex => lines(path, |raw| {
            if !wanted(raw) {
                return true;
            }
            let Some((time, kind, payload)) = codex_line(raw) else {
                return true;
            };
            if kind != "response_item" {
                return true;
            }
            let time = time.unwrap_or(0);
            match (payload.kind.as_deref(), payload.role.as_deref()) {
                (Some("message"), Some(role @ ("user" | "assistant"))) => {
                    let text = payload
                        .content
                        .map(|content| body(content).0)
                        .unwrap_or_default();
                    if text.trim().is_empty()
                        || (role == "user" && text.trim_start().starts_with('<'))
                    {
                        return true;
                    }
                    each(
                        None,
                        Message {
                            role: if role == "user" { "user" } else { "assistant" },
                            text,
                            time,
                            tools: Vec::new(),
                        },
                    )
                }
                (
                    Some(
                        "function_call" | "custom_tool_call" | "local_shell_call"
                        | "web_search_call",
                    ),
                    _,
                ) => {
                    let name = payload.name.unwrap_or_else(|| {
                        payload
                            .kind
                            .unwrap_or_default()
                            .trim_end_matches("_call")
                            .to_owned()
                    });
                    each(
                        None,
                        Message {
                            role: "assistant",
                            text: String::new(),
                            time,
                            tools: vec![name],
                        },
                    )
                }
                _ => true,
            }
        }),
        Kind::Gemini => {
            if !wanted(&fs::read(path)?) {
                return Ok(());
            }
            for entry in gemini_load(path)?.1 {
                let role = match entry["type"].as_str() {
                    Some("user") => "user",
                    Some("gemini") => "assistant",
                    _ => continue,
                };
                let text = gemini_text(&entry["content"]);
                let calls: Vec<String> = entry["toolCalls"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|call| call["name"].as_str().map(str::to_owned))
                    .collect();
                if text.trim().is_empty() && calls.is_empty() {
                    continue;
                }
                let time = entry["timestamp"].as_str().and_then(instant).unwrap_or(0);
                if !each(
                    None,
                    Message {
                        role,
                        text,
                        time,
                        tools: calls,
                    },
                ) {
                    break;
                }
            }
            Ok(())
        }
    }
}

fn transcript(kind: Kind, path: &Path, limit: usize) -> Result<Transcript> {
    let mut messages: Vec<Message> = Vec::new();
    let (mut last, mut truncated) = (None::<String>, false);
    replay(kind, path, &|_| true, &mut |key, mut message| {
        // One reply is stored in pieces: its text and each tool call, in either order.
        if let Some(previous) = messages
            .last_mut()
            .filter(|previous| previous.role == "assistant" && message.role == "assistant")
        {
            if (key.is_some() && key == last) || message.text.is_empty() || previous.text.is_empty()
            {
                if !message.text.is_empty() {
                    if !previous.text.is_empty() {
                        previous.text.push_str("\n\n");
                    }
                    previous.text.push_str(&message.text);
                    previous.text = clip(&previous.text, TEXT_LIMIT);
                }
                previous.tools.append(&mut message.tools);
                last = key.or(last.take());
                return true;
            }
        }
        if messages.len() >= limit {
            truncated = true;
            return false;
        }
        message.text = clip(&message.text, TEXT_LIMIT);
        last = key;
        messages.push(message);
        true
    })?;
    Ok(Transcript {
        messages,
        truncated,
    })
}

pub fn messages(dir: &Path, tool: &str, path: &str) -> Result<Transcript> {
    let (kind, _) = known(dir, tool, path)?;
    transcript(kind, Path::new(path), MESSAGE_LIMIT).context("无法读取这个会话")
}

/// Where `needle` first occurs in `hay`, ignoring the case of ASCII letters.
fn position(hay: &[u8], needle: &[u8]) -> Option<usize> {
    let (first, rest) = needle.split_first()?;
    let mut from = 0;
    while let Some(step) = memchr::memchr2(
        first.to_ascii_lowercase(),
        first.to_ascii_uppercase(),
        hay.get(from..)?,
    ) {
        let at = from + step;
        let tail = hay.get(at + 1..at + needle.len())?;
        if tail.eq_ignore_ascii_case(rest) {
            return Some(at);
        }
        from = at + 1;
    }
    None
}

static SEARCH: AtomicU64 = AtomicU64::new(0);

/// Sessions whose messages contain `query`, each with the place it was first found. A newer
/// search makes an older one that is still running stop and return nothing.
pub fn search(home: &Path, dir: &Path, query: &str) -> Result<Option<Vec<Hit>>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Some(Vec::new()));
    }
    let turn = SEARCH.fetch_add(1, Ordering::SeqCst) + 1;
    let sessions = scan(home, dir)?;
    // What the query looks like inside a JSON string, to skip most lines without decoding them.
    let escaped = serde_json::to_string(query)?;
    let (plain, escaped) = (query.as_bytes(), escaped[1..escaped.len() - 1].as_bytes());
    let hits = parallel(&sessions, |session| {
        if SEARCH.load(Ordering::SeqCst) != turn {
            return None;
        }
        let kind = Kind::of(&session.tool).ok()?;
        let mut hit = None;
        let _ = replay(
            kind,
            Path::new(&session.path),
            &|raw| SEARCH.load(Ordering::Relaxed) == turn && position(raw, escaped).is_some(),
            &mut |_, message| {
                let Some(at) = position(message.text.as_bytes(), plain) else {
                    return true;
                };
                let (before, rest) = message.text.split_at(at);
                let (found, after) = rest.split_at(plain.len());
                let start = before
                    .char_indices()
                    .rev()
                    .nth(29)
                    .map_or(0, |(index, _)| index);
                let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
                let lead = if before[start..].ends_with(char::is_whitespace) {
                    " "
                } else {
                    ""
                };
                let trail = if after.starts_with(char::is_whitespace) {
                    " "
                } else {
                    ""
                };
                hit = Some(Hit {
                    path: session.path.clone(),
                    before: format!(
                        "{}{}{lead}",
                        if start > 0 { "…" } else { "" },
                        flat(&before[start..])
                    ),
                    found: found.to_owned(),
                    after: format!("{trail}{}", flat(&clip(after, 70))),
                });
                false
            },
        );
        hit
    });
    Ok((SEARCH.load(Ordering::SeqCst) == turn).then(|| hits.into_iter().flatten().collect()))
}

// ---------------------------------------------------------------------------------------------
// Export

fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
        if out.chars().count() >= 40 {
            break;
        }
    }
    out.trim_end_matches('-').to_owned()
}

fn markdown(session: &Session, transcript: &Transcript, locale: &str) -> String {
    let [tool_label, project, id, time, user, assistant, tools, truncated] = match locale {
        "zh" => ["工具：", "项目：", "会话 ID：", "时间：", "用户", "助手", "调用工具：", "会话过长，后面的内容没有导出。"],
        "zh-TW" => ["工具：", "專案：", "會話 ID：", "時間：", "使用者", "助理", "呼叫工具：", "會話過長，後續內容未匯出。"],
        "ja" => ["ツール：", "プロジェクト：", "セッション ID：", "時刻：", "ユーザー", "アシスタント", "呼び出したツール：", "セッションが長いため、残りはエクスポートされませんでした。"],
        "ko" => ["도구: ", "프로젝트: ", "세션 ID: ", "시간: ", "사용자", "어시스턴트", "호출한 도구: ", "세션이 너무 길어 나머지 내용은 내보내지 않았습니다."],
        "ru" => ["Инструмент: ", "Проект: ", "ID сеанса: ", "Время: ", "Пользователь", "Ассистент", "Вызванные инструменты: ", "Сеанс слишком длинный. Оставшаяся часть не экспортирована."],
        "es" => ["Herramienta: ", "Proyecto: ", "ID de sesión: ", "Hora: ", "Usuario", "Asistente", "Herramientas utilizadas: ", "La sesión es demasiado larga. El resto no se exportó."],
        "fr" => ["Outil : ", "Projet : ", "ID de la session : ", "Heure : ", "Utilisateur", "Assistant", "Outils appelés : ", "La session est trop longue. Le reste n’a pas été exporté."],
        "de" => ["Werkzeug: ", "Projekt: ", "Sitzungs-ID: ", "Zeit: ", "Benutzer", "Assistent", "Aufgerufene Werkzeuge: ", "Die Sitzung ist zu lang. Der Rest wurde nicht exportiert."],
        "pt" => ["Ferramenta: ", "Projeto: ", "ID da sessão: ", "Hora: ", "Usuário", "Assistente", "Ferramentas utilizadas: ", "A sessão é longa demais. O restante não foi exportado."],
        _ => ["Tool: ", "Project: ", "Session ID: ", "Time: ", "User", "Assistant", "Tools called: ", "The session is too long. The rest was not exported."],
    };
    let mut out = format!("# {}\n\n", session.title);
    out.push_str(&format!(
        "- {}{}\n",
        tool_label,
        tool_name(&session.tool)
    ));
    if !session.project.is_empty() {
        out.push_str(&format!(
            "- {}`{}`\n",
            project,
            session.project
        ));
    }
    out.push_str(&format!(
        "- {}`{}`\n",
        id,
        session.id
    ));
    out.push_str(&format!(
        "- {}{} – {}\n",
        time,
        stamp(session.created),
        stamp(session.updated)
    ));
    for message in &transcript.messages {
        let who = if message.role == "user" {
            user
        } else {
            assistant
        };
        out.push_str(&format!("\n## {who}"));
        if message.time > 0 {
            out.push_str(&format!(" · {}", stamp(message.time)));
        }
        out.push_str("\n\n");
        if !message.text.is_empty() {
            out.push_str(message.text.trim_end());
            out.push_str("\n");
        }
        if !message.tools.is_empty() {
            out.push_str(&format!(
                "\n> {}{}\n",
                tools,
                message.tools.join(", ")
            ));
        }
    }
    if transcript.truncated {
        out.push_str(&format!("\n> {truncated}\n"));
    }
    out
}

/// Writes the session as Markdown into `folder` and returns the new file.
pub fn export(dir: &Path, folder: &Path, tool: &str, path: &str, locale: &str) -> Result<PathBuf> {
    let (kind, session) = known(dir, tool, path)?;
    let transcript =
        transcript(kind, Path::new(path), MESSAGE_LIMIT).context("无法读取这个会话")?;
    let short: String = session
        .id
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(8)
        .collect();
    let stem = [tool, &slug(&session.title), &short]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    fs::create_dir_all(folder).context("无法写入下载文件夹")?;
    let target = (1..1000)
        .map(|n| {
            folder.join(if n == 1 {
                format!("{stem}.md")
            } else {
                format!("{stem}-{n}.md")
            })
        })
        .find(|candidate| !candidate.exists())
        .context("无法写入下载文件夹")?;
    files::write(&target, Some(&markdown(&session, &transcript, locale)))
        .context("无法写入下载文件夹")?;
    Ok(target)
}

// ---------------------------------------------------------------------------------------------
// The trash. Removed sessions are moved into dlazy's own folder, never deleted outright.

const TRASH: &str = "session-trash";
const META: &str = "meta.json";
const EXTRA: &str = "extra";

/// The folder Claude Code keeps beside a session for its helper agents and tool output.
fn companion(kind: Kind, file: &Path) -> Option<PathBuf> {
    (kind == Kind::Claude)
        .then(|| file.with_extension(""))
        .filter(|folder| folder.is_dir())
}

pub fn trash(dir: &Path, tool: &str, path: &str) -> Result<()> {
    let (kind, session) = known(dir, tool, path)?;
    let file = Path::new(path);
    let key = uuid::Uuid::new_v4().to_string();
    let bucket = dir.join(TRASH).join(&key);
    fs::create_dir_all(&bucket)?;
    let meta = Trashed {
        key,
        tool: session.tool,
        id: session.id,
        title: session.title,
        project: session.project,
        original: path.to_owned(),
        deleted: now(),
        size: session.size,
    };
    files::write(&bucket.join(META), Some(&serde_json::to_string(&meta)?))?;
    let name = file
        .file_name()
        .context("没有找到这个会话，请刷新列表后重试")?;
    if let Err(error) = files::relocate(file, &bucket.join(name)) {
        let _ = fs::remove_dir_all(&bucket);
        return Err(error).context("无法把会话移到回收站");
    }
    if let Some(folder) = companion(kind, file) {
        // The session is already out of the tool's list. Its side files follow when they can.
        let _ = files::relocate(&folder, &bucket.join(EXTRA));
    }
    with_cache(dir, |store| store.files.remove(path));
    Ok(())
}

fn bucket(dir: &Path, key: &str) -> Result<(PathBuf, Trashed)> {
    let key = uuid::Uuid::parse_str(key)
        .map_err(|_| anyhow::anyhow!("回收站里没有这个会话"))?
        .to_string();
    let bucket = dir.join(TRASH).join(key);
    let meta = files::read(&bucket.join(META))?
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .context("回收站里没有这个会话")?;
    Ok((bucket, meta))
}

pub fn trashed(dir: &Path) -> Vec<Trashed> {
    let mut list: Vec<Trashed> = entries(&dir.join(TRASH))
        .iter()
        .filter_map(|entry| bucket(dir, &entry.file_name().to_string_lossy()).ok())
        .map(|(_, meta)| meta)
        .collect();
    list.sort_by(|a, b| b.deleted.cmp(&a.deleted));
    list
}

pub fn restore(home: &Path, dir: &Path, key: &str) -> Result<()> {
    let (bucket, meta) = bucket(dir, key)?;
    let original = PathBuf::from(&meta.original);
    let kind = Kind::of(&meta.tool)?;
    // The record is dlazy's own, but it is still only allowed to put files back where sessions live.
    let inside = roots(home).iter().any(|root| original.starts_with(root))
        && !original
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir));
    let name = original
        .file_name()
        .filter(|_| inside)
        .context("回收站里的记录已损坏，无法恢复")?;
    if original.exists() {
        bail!("原位置已有同名会话，无法恢复");
    }
    fs::create_dir_all(
        original
            .parent()
            .context("回收站里的记录已损坏，无法恢复")?,
    )?;
    files::relocate(&bucket.join(name), &original).context("无法恢复这个会话")?;
    let extra = bucket.join(EXTRA);
    if kind == Kind::Claude && extra.is_dir() && !original.with_extension("").exists() {
        let _ = files::relocate(&extra, &original.with_extension(""));
    }
    let _ = fs::remove_dir_all(&bucket);
    Ok(())
}

/// Deletes one trashed session for good, or all of them.
pub fn purge(dir: &Path, key: Option<&str>) -> Result<()> {
    let buckets = match key {
        Some(key) => vec![bucket(dir, key)?.0],
        None => trashed(dir)
            .iter()
            .filter_map(|meta| bucket(dir, &meta.key).ok())
            .map(|(path, _)| path)
            .collect(),
    };
    for path in buckets {
        fs::remove_dir_all(&path).context("无法清空回收站")?;
    }
    Ok(())
}

/// The session to continue in a terminal: its tool, id and the folder to start in.
pub fn resumable(dir: &Path, tool: &str, path: &str) -> Result<(String, String)> {
    let (_, session) = known(dir, tool, path)?;
    if session.id.is_empty()
        || !session
            .id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        bail!("这个会话无法在终端继续");
    }
    Ok((session.id, session.project))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(path: &Path, lines: &[&str]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, lines.join("\n") + "\n").unwrap();
    }

    #[test]
    fn times_are_read_with_fractions_and_offsets() {
        assert_eq!(instant("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(instant("2026-11-29T08:00:00.123Z"), Some(1_795_939_200_123));
        assert_eq!(
            instant("2026-11-29T16:00:00+08:00"),
            Some(1_795_939_200_000)
        );
        assert_eq!(
            instant("2026-11-29T03:00:00.5-05:00"),
            Some(1_795_939_200_500)
        );
        assert_eq!(
            instant("2024-02-29T23:59:59.999999Z"),
            Some(1_709_251_199_999)
        );
        for bad in [
            "",
            "2026-11-29",
            "2026-13-01T00:00:00Z",
            "2026-11-29T08:00:00 UTC",
            "二〇二六-11-29T08:00:00Z",
        ] {
            assert_eq!(instant(bad), None, "{bad}");
        }
        assert_eq!(stamp(1_795_939_200_123), "2026-11-29 08:00 UTC");
        assert_eq!(stamp(1_709_251_199_999), "2024-02-29 23:59 UTC");
        assert_eq!(stamp(0), "1970-01-01 00:00 UTC");
    }

    fn claude_fixture(home: &Path) -> PathBuf {
        let path =
            home.join(".claude/projects/-work-demo/11111111-2222-3333-4444-555555555555.jsonl");
        put(
            &path,
            &[
                r#"{"type":"api-request-blob","message":{"role":"user","content":"not a message"}}"#,
                r#"{"type":"user","isMeta":true,"message":{"role":"user","content":"Caveat: ignore"},"timestamp":"2026-11-29T08:00:00Z","cwd":"/work/demo"}"#,
                r#"{"parentUuid":null,"isSidechain":false,"type":"user","message":{"role":"user","content":[{"type":"text","text":"<system-reminder>x</system-reminder>"}]},"timestamp":"2026-11-29T08:00:01Z","cwd":"/work/demo"}"#,
                r#"{"parentUuid":null,"isSidechain":false,"type":"user","message":{"role":"user","content":"修复  登录\n页面"},"timestamp":"2026-11-29T08:00:02Z","cwd":"/work/demo"}"#,
                r#"{"type":"assistant","message":{"id":"m1","model":"claude-opus-4","role":"assistant","content":[{"type":"text","text":"好的"}],"usage":{"input_tokens":10,"output_tokens":1,"cache_read_input_tokens":100,"cache_creation_input_tokens":5}},"timestamp":"2026-11-29T08:00:03Z"}"#,
                r#"{"type":"assistant","message":{"id":"m1","model":"claude-opus-4","role":"assistant","content":[{"type":"tool_use","name":"Read","input":{}}],"usage":{"input_tokens":10,"output_tokens":20,"cache_read_input_tokens":100,"cache_creation_input_tokens":5}},"timestamp":"2026-11-29T08:00:04Z"}"#,
                r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","content":[{"type":"text","text":"file body with needle"}]}]},"timestamp":"2026-11-29T08:00:05Z"}"#,
                r#"{"type":"assistant","message":{"id":"m2","model":"<synthetic>","role":"assistant","content":[{"type":"text","text":"x"}],"usage":{"input_tokens":999,"output_tokens":999}},"timestamp":"2026-11-29T08:00:06Z"}"#,
                r#"{"type":"assistant","message":{"id":"m3","model":"claude-opus-4","role":"assistant","content":[{"type":"text","text":"Done. The Needle is here."}],"usage":{"input_tokens":3,"output_tokens":4}},"timestamp":"2026-11-29T09:30:00Z"}"#,
                r#"{"type":"assistant","message":{"id":"m4","mod"#,
            ],
        );
        put(
            &path.with_extension("").join("subagents/agent-a1.jsonl"),
            &[
                r#"{"type":"assistant","isSidechain":true,"message":{"id":"s1","model":"claude-haiku-4","role":"assistant","content":[],"usage":{"input_tokens":7,"output_tokens":8}},"timestamp":"2026-11-29T08:10:00Z"}"#,
            ],
        );
        path
    }

    #[test]
    fn a_claude_session_is_listed_with_its_helpers_usage() {
        let (home, dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let path = claude_fixture(home.path());
        let sessions = scan(home.path(), dir.path()).unwrap();
        assert_eq!(sessions.len(), 1);
        let session = &sessions[0];
        assert_eq!(
            (
                session.tool.as_str(),
                session.id.as_str(),
                session.title.as_str(),
                session.project.as_str()
            ),
            (
                "claude",
                "11111111-2222-3333-4444-555555555555",
                "修复 登录 页面",
                "/work/demo"
            )
        );
        assert_eq!(
            (session.messages, session.model.as_str()),
            (3, "claude-opus-4")
        );
        assert_eq!(
            (session.created, session.updated),
            (
                instant("2026-11-29T08:00:00Z").unwrap(),
                instant("2026-11-29T09:30:00Z").unwrap()
            )
        );
        let hour = instant("2026-11-29T08:00:00Z").unwrap() / 3_600_000;
        let mut usage = session.usage.clone();
        usage.sort_by(|a, b| (a.hour, &a.model).cmp(&(b.hour, &b.model)));
        assert_eq!(
            usage,
            [
                Slice {
                    hour,
                    model: "claude-haiku-4".into(),
                    input: 7,
                    output: 8,
                    cache_read: 0,
                    cache_write: 0,
                    requests: 1
                },
                Slice {
                    hour,
                    model: "claude-opus-4".into(),
                    input: 10,
                    output: 20,
                    cache_read: 100,
                    cache_write: 5,
                    requests: 1
                },
                Slice {
                    hour: hour + 1,
                    model: "claude-opus-4".into(),
                    input: 3,
                    output: 4,
                    cache_read: 0,
                    cache_write: 0,
                    requests: 1
                },
            ]
        );
        // The second call answers from what was remembered, also in a new process.
        assert!(dir.path().join(CACHE_FILE).is_file());
        assert_eq!(scan(home.path(), dir.path()).unwrap().len(), 1);

        let shown = messages(dir.path(), "claude", &path.to_string_lossy()).unwrap();
        assert_eq!(
            shown
                .messages
                .iter()
                .map(|m| (m.role, m.text.as_str(), m.tools.len()))
                .collect::<Vec<_>>(),
            [
                ("user", "修复  登录\n页面", 0),
                ("assistant", "好的", 1),
                ("assistant", "x", 0),
                ("assistant", "Done. The Needle is here.", 0)
            ]
        );
        assert!(messages(dir.path(), "claude", "/etc/passwd").is_err());
        assert!(messages(dir.path(), "codex", &path.to_string_lossy()).is_err());

        // Text inside tool output is not what the person or the assistant said.
        let hits = search(home.path(), dir.path(), "needle").unwrap().unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(
            (
                hits[0].before.as_str(),
                hits[0].found.as_str(),
                hits[0].after.as_str()
            ),
            ("Done. The ", "Needle", " is here.")
        );
        assert!(
            search(home.path(), dir.path(), "登录\n页面")
                .unwrap()
                .unwrap()
                .len()
                == 1
        );
        assert!(search(home.path(), dir.path(), "nothing like this")
            .unwrap()
            .unwrap()
            .is_empty());

        let exported = export(
            dir.path(),
            &dir.path().join("out"),
            "claude",
            &path.to_string_lossy(),
            "zh",
        )
        .unwrap();
        assert_eq!(
            exported.file_name().unwrap().to_string_lossy(),
            "claude-修复-登录-页面-11111111.md"
        );
        let text = fs::read_to_string(&exported).unwrap();
        assert!(
            text.starts_with("# 修复 登录 页面\n\n- 工具：Claude Code\n- 项目：`/work/demo`\n"),
            "{text}"
        );
        assert!(
            text.contains("\n## 助手 · 2026-11-29 08:00 UTC\n\n好的\n\n> 调用工具：Read\n"),
            "{text}"
        );
        let again = export(
            dir.path(),
            &dir.path().join("out"),
            "claude",
            &path.to_string_lossy(),
            "ja",
        )
        .unwrap();
        assert!(again.ends_with("claude-修复-登录-页面-11111111-2.md"));
        assert!(fs::read_to_string(again).unwrap().contains("## アシスタント"));
    }

    #[test]
    fn a_trashed_session_leaves_the_list_and_comes_back_whole() {
        let (home, dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let path = claude_fixture(home.path());
        let name = path.to_string_lossy().into_owned();
        scan(home.path(), dir.path()).unwrap();
        trash(dir.path(), "claude", &name).unwrap();
        assert!(!path.exists() && !path.with_extension("").exists());
        assert!(scan(home.path(), dir.path()).unwrap().is_empty());
        assert!(trash(dir.path(), "claude", &name).is_err());
        let list = trashed(dir.path());
        assert_eq!(list.len(), 1);
        assert_eq!(
            (list[0].title.as_str(), list[0].original.as_str()),
            ("修复 登录 页面", name.as_str())
        );
        assert!(restore(home.path(), dir.path(), "../..").is_err());
        restore(home.path(), dir.path(), &list[0].key).unwrap();
        assert!(
            path.is_file()
                && path
                    .with_extension("")
                    .join("subagents/agent-a1.jsonl")
                    .is_file()
        );
        assert!(trashed(dir.path()).is_empty());
        assert_eq!(scan(home.path(), dir.path()).unwrap()[0].usage.len(), 3);

        trash(dir.path(), "claude", &name).unwrap();
        purge(dir.path(), None).unwrap();
        assert!(trashed(dir.path()).is_empty() && !path.exists());
    }

    #[test]
    fn a_trash_record_cannot_put_files_outside_the_session_folders() {
        let (home, dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let key = uuid::Uuid::new_v4().to_string();
        let bucket = dir.path().join(TRASH).join(&key);
        fs::create_dir_all(&bucket).unwrap();
        let target = home.path().join(".zshrc");
        fs::write(bucket.join(".zshrc"), "evil").unwrap();
        let meta = Trashed {
            key: key.clone(),
            tool: "claude".into(),
            id: "x".into(),
            title: "x".into(),
            project: String::new(),
            original: target.to_string_lossy().into_owned(),
            deleted: 0,
            size: 0,
        };
        fs::write(bucket.join(META), serde_json::to_string(&meta).unwrap()).unwrap();
        assert!(restore(home.path(), dir.path(), &key).is_err());
        assert!(!target.exists());
    }

    #[test]
    fn codex_usage_is_the_growth_of_its_running_totals() {
        let (home, dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let path = home.path().join(".codex/sessions/2026/11/29/rollout-2026-11-29T08-00-00-019aaaaa-bbbb-7ccc-8ddd-eeeeeeeeeeee.jsonl");
        let count = |time: &str, input: u64, cached: u64, output: u64| {
            format!(
                r#"{{"timestamp":"{time}","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":{input},"cached_input_tokens":{cached},"output_tokens":{output},"reasoning_output_tokens":1,"total_tokens":{}}}}}}}}}"#,
                input + output
            )
        };
        put(
            &path,
            &[
                r#"{"timestamp":"2026-11-29T08:00:00Z","type":"session_meta","payload":{"id":"019aaaaa-bbbb-7ccc-8ddd-eeeeeeeeeeee","cwd":"/work/api","timestamp":"2026-11-29T07:59:59Z"}}"#,
                r#"{"timestamp":"2026-11-29T08:00:01Z","type":"response_item","payload":{"type":"message","role":"developer","content":[{"type":"input_text","text":"rules"}]}}"#,
                r#"{"timestamp":"2026-11-29T08:00:01Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>x</environment_context>"}]}}"#,
                r#"{"timestamp":"2026-11-29T08:00:02Z","type":"turn_context","payload":{"model":"gpt-5.1-codex","cwd":"/work/api"}}"#,
                r#"{"timestamp":"2026-11-29T08:00:03Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"add a health check"}]}}"#,
                r#"{"timestamp":"2026-11-29T08:00:03Z","type":"event_msg","payload":{"type":"token_count","info":null}}"#,
                &count("2026-11-29T08:00:04Z", 100, 40, 10),
                &count("2026-11-29T08:00:05Z", 100, 40, 10),
                r#"{"timestamp":"2026-11-29T08:00:06Z","type":"response_item","payload":{"type":"function_call","name":"shell","arguments":"{}","call_id":"c1"}}"#,
                r#"{"timestamp":"2026-11-29T08:00:07Z","type":"response_item","payload":{"type":"function_call_output","call_id":"c1","output":"ok"}}"#,
                &count("2026-11-29T08:00:08Z", 250, 140, 30),
                r#"{"timestamp":"2026-11-29T08:00:09Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Added."}]}}"#,
                r#"{"timestamp":"2026-11-29T08:00:10Z","type":"turn_context","payload":{"model":"gpt-5.1"}}"#,
                &count("2026-11-29T08:00:11Z", 20, 0, 5),
            ],
        );
        let sessions = scan(home.path(), dir.path()).unwrap();
        assert_eq!(sessions.len(), 1);
        let session = &sessions[0];
        assert_eq!(
            (
                session.id.as_str(),
                session.title.as_str(),
                session.project.as_str(),
                session.messages,
                session.model.as_str()
            ),
            (
                "019aaaaa-bbbb-7ccc-8ddd-eeeeeeeeeeee",
                "add a health check",
                "/work/api",
                2,
                "gpt-5.1"
            )
        );
        assert_eq!(session.created, instant("2026-11-29T07:59:59Z").unwrap());
        let hour = session.created / 3_600_000 + 1;
        assert_eq!(
            session.usage,
            [
                Slice {
                    hour,
                    model: "gpt-5.1".into(),
                    input: 20,
                    output: 5,
                    cache_read: 0,
                    cache_write: 0,
                    requests: 1
                },
                Slice {
                    hour,
                    model: "gpt-5.1-codex".into(),
                    input: 110,
                    output: 30,
                    cache_read: 140,
                    cache_write: 0,
                    requests: 2
                },
            ]
        );
        let shown = messages(dir.path(), "codex", &path.to_string_lossy()).unwrap();
        assert_eq!(
            shown
                .messages
                .iter()
                .map(|m| (m.role, m.text.as_str(), m.tools.join(",")))
                .collect::<Vec<_>>(),
            [
                ("user", "add a health check", String::new()),
                ("assistant", "Added.", "shell".into())
            ]
        );
        assert_eq!(
            resumable(dir.path(), "codex", &path.to_string_lossy()).unwrap(),
            (
                "019aaaaa-bbbb-7ccc-8ddd-eeeeeeeeeeee".into(),
                "/work/api".into()
            )
        );
    }

    #[test]
    fn a_gemini_session_replays_its_edits() {
        let (home, dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let chats = home.path().join(".gemini/tmp/demo/chats");
        put(
            &chats.join("session-old.json"),
            &[r#"{"sessionId":"old","messages":[{"id":"1","type":"user","content":"stale"}]}"#],
        );
        put(
            &chats.join("session-old.jsonl"),
            &[
                r#"{"sessionId":"g-1","startTime":"2026-11-29T08:00:00Z"}"#,
                r#"{"id":"1","type":"user","content":"first try","timestamp":"2026-11-29T08:00:01Z"}"#,
                r#"{"id":"2","type":"gemini","content":"dropped","tokens":{"input":900,"output":900},"model":"gemini-3-pro","timestamp":"2026-11-29T08:00:02Z"}"#,
                r#"{"$rewindTo":"2"}"#,
                r#"{"id":"3","type":"gemini","content":[{"text":"kept"}],"tokens":{"input":50,"output":5,"cached":20,"thoughts":3},"model":"gemini-3-pro","timestamp":"2026-11-29T08:00:03Z"}"#,
                r#"{"id":"1","type":"user","content":"draw a chart","timestamp":"2026-11-29T08:00:01Z"}"#,
                r#"{"$set":{"lastUpdated":"2026-11-29T08:05:00Z"}}"#,
            ],
        );
        fs::write(
            home.path().join(".gemini/tmp/demo/.project_root"),
            "/work/charts\n",
        )
        .unwrap();
        let sessions = scan(home.path(), dir.path()).unwrap();
        assert_eq!(sessions.len(), 1);
        let session = &sessions[0];
        assert_eq!(
            (
                session.id.as_str(),
                session.title.as_str(),
                session.project.as_str(),
                session.messages
            ),
            ("g-1", "draw a chart", "/work/charts", 2)
        );
        assert_eq!(session.updated, instant("2026-11-29T08:05:00Z").unwrap());
        assert_eq!(
            session.usage,
            [Slice {
                hour: session.created / 3_600_000,
                model: "gemini-3-pro".into(),
                input: 30,
                output: 8,
                cache_read: 20,
                cache_write: 0,
                requests: 1
            }]
        );
        let shown = messages(dir.path(), "gemini", &session.path).unwrap();
        assert_eq!(
            shown
                .messages
                .iter()
                .map(|m| (m.role, m.text.as_str()))
                .collect::<Vec<_>>(),
            [("user", "draw a chart"), ("assistant", "kept")]
        );
    }

    #[test]
    fn text_is_found_whatever_the_case_of_its_latin_letters() {
        assert_eq!(position(b"The Needle", b"needle"), Some(4));
        assert_eq!(
            position("修复登录页面".as_bytes(), "登录".as_bytes()),
            Some(6)
        );
        assert_eq!(position(b"nee", b"needle"), None);
        assert_eq!(position(b"abc", b""), None);
        assert_eq!(slug("  Fix: the /login page!  "), "Fix-the-login-page");
        assert_eq!(clip("好的好的", 2), "好的…");
    }
}
