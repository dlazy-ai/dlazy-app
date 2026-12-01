use crate::{
    files,
    tools::{dir, Tool},
};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::{
    env,
    path::{Path, PathBuf},
};
use toml_edit::{value, DocumentMut, Item, Table};

#[derive(Clone, Deserialize, Serialize)]
pub struct Model {
    pub id: String,
    pub name: Option<String>,
    pub mode: String,
    pub supported_protocols: Vec<String>,
    pub context_window: Option<u64>,
    pub max_output_tokens: Option<u64>,
    #[serde(default, skip_serializing)]
    pub created: Option<u64>,
}

impl Model {
    fn name(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id)
    }
    fn context(&self) -> u64 {
        self.context_window.filter(|n| *n > 0).unwrap_or(32768)
    }
    fn output(&self) -> u64 {
        self.max_output_tokens.filter(|n| *n > 0).unwrap_or(4096)
    }
}

type Change = (PathBuf, Option<String>, String);

pub(crate) fn object(v: &mut Value) -> Result<&mut Map<String, Value>> {
    v.as_object_mut().context("配置结构与当前版本不兼容")
}
fn node<'a>(root: &'a mut Value, key: &str) -> Result<&'a mut Value> {
    let node = object(root)?.entry(key).or_insert_with(|| json!({}));
    // An empty YAML key such as `providers:` reads as null.
    if node.is_null() {
        *node = json!({});
    }
    object(node)?;
    Ok(node)
}
fn array<'a>(root: &'a mut Value, key: &str) -> Result<&'a mut Vec<Value>> {
    object(root)?
        .entry(key)
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .context("配置中的列表格式不兼容")
}
fn fresh(root: &mut Value, key: &str, entry: Value) -> Result<()> {
    let map = object(root)?;
    if map.contains_key(key) {
        bail!("配置中已存在 {key}，请先在工具里移除或重命名该项");
    }
    map.insert(key.into(), entry);
    Ok(())
}
fn append_unique(root: &mut Value, key: &str, id_field: &str, entry: Value) -> Result<()> {
    let list = array(root, key)?;
    if list
        .iter()
        .any(|item| item.get(id_field) == entry.get(id_field))
    {
        bail!("工具中已存在同名配置，应用已停止");
    }
    list.push(entry);
    Ok(())
}
fn edit(path: PathBuf, transform: impl FnOnce(&str) -> Result<String>) -> Result<Change> {
    let before = files::read(&path)?;
    let after = transform(before.as_deref().unwrap_or_default())
        .with_context(|| format!("无法更新 {}", path.display()))?;
    Ok((path, before, after))
}
pub(crate) fn parse(raw: &str, yaml: bool) -> Result<Value> {
    let raw = raw.trim_start_matches('\u{feff}');
    if raw.trim().is_empty() {
        Ok(json!({}))
    } else if yaml {
        serde_yaml::from_str(raw).map_err(|_| anyhow::anyhow!("YAML 格式不兼容，原配置已保留"))
    } else {
        // OpenCode, OpenClaw and others accept comments, trailing commas and bare keys.
        serde_json::from_str(raw)
            .or_else(|_| json5::from_str(raw))
            .map_err(|_| anyhow::anyhow!("配置不是可识别的 JSON，原配置已保留"))
    }
}
/// Rewrites only the top-level keys that changed, so comments and layout around them stay.
/// Returns nothing when the file is not a plain block mapping; the caller then prints it whole.
fn splice_yaml(raw: &str, before: &Value, after: &Value) -> Option<String> {
    let (old, new) = (before.as_object()?, after.as_object()?);
    let lines: Vec<&str> = raw.split_inclusive('\n').collect();
    let mut starts = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let first = line.chars().next()?;
        if first.is_whitespace() || first == '#' {
            continue;
        }
        if !(first.is_alphanumeric() || matches!(first, '_' | '"' | '\'')) {
            return None;
        }
        let name = line.split_once(':')?.0.trim();
        starts.push((index, name.trim_matches(['"', '\'']).to_owned()));
    }
    if starts.len() != old.len() || !starts.iter().all(|(_, name)| old.contains_key(name)) {
        return None;
    }
    let block = |name: &str, value: &Value| serde_yaml::to_string(&json!({ name: value })).ok();
    let mut out = String::new();
    let mut at = 0;
    for (position, (start, name)) in starts.iter().enumerate() {
        let next = starts
            .get(position + 1)
            .map_or(lines.len(), |(next, _)| *next);
        // Blank lines and comments above the next key belong to that key.
        let end = (*start..next)
            .rev()
            .find(|line| {
                let text = lines[*line].trim_end();
                !text.is_empty() && !text.starts_with('#')
            })
            .map_or(next, |line| line + 1);
        out.extend(lines[at..*start].iter().copied());
        match new.get(name) {
            Some(value) if value == &old[name] => out.extend(lines[*start..end].iter().copied()),
            Some(value) => out.push_str(&block(name, value)?),
            None => {}
        }
        at = end;
    }
    out.extend(lines[at..].iter().copied());
    for (name, value) in new.iter().filter(|(name, _)| !old.contains_key(*name)) {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&block(name, value)?);
    }
    // Anchors, flow style or odd keys: only trust a result that reads back as intended.
    (serde_yaml::from_str::<Value>(&out).ok()? == *after).then_some(out)
}
pub(crate) fn print(root: &Value, yaml: bool) -> Result<String> {
    if yaml {
        Ok(serde_yaml::to_string(root)?)
    } else {
        Ok(format!("{}\n", serde_json::to_string_pretty(root)?))
    }
}
fn data(path: PathBuf, transform: impl FnOnce(&mut Value) -> Result<()>) -> Result<Change> {
    let yaml = matches!(
        path.extension().and_then(|ex| ex.to_str()),
        Some("yaml" | "yml")
    );
    edit(path, |raw| {
        let before = parse(raw, yaml)?;
        let mut root = before.clone();
        object(&mut root)?;
        transform(&mut root)?;
        match yaml.then(|| splice_yaml(raw, &before, &root)).flatten() {
            Some(text) => Ok(text),
            None => print(&root, yaml),
        }
    })
}
fn table<'a>(parent: &'a mut Table, name: &str) -> Result<&'a mut Table> {
    if !parent.contains_key(name) {
        let mut table = Table::new();
        table.set_implicit(true);
        parent.insert(name, Item::Table(table));
    }
    parent
        .get_mut(name)
        .and_then(Item::as_table_mut)
        .context("TOML 配置结构不兼容")
}
fn add_table(parent: &mut Table, name: &str, fields: &[(&str, Item)]) -> Result<()> {
    if parent.contains_key(name) {
        bail!("配置中已存在 {name}");
    }
    let mut section = Table::new();
    for (key, val) in fields {
        section.insert(key, val.clone());
    }
    parent.insert(name, Item::Table(section));
    Ok(())
}
fn toml(path: PathBuf, transform: impl FnOnce(&mut Table) -> Result<()>) -> Result<Change> {
    edit(path, |raw| {
        let mut doc: DocumentMut = raw
            .parse()
            .map_err(|_| anyhow::anyhow!("TOML 格式无效，原配置已保留"))?;
        transform(doc.as_table_mut())?;
        Ok(doc.to_string())
    })
}
/// Sets `updates` and drops `removed` in a dotenv file, keeping every other line.
fn dotenv(raw: &str, updates: &[(&str, &str)], removed: &[&str]) -> String {
    let mut kept: Vec<_> = raw
        .lines()
        .filter(|line| {
            let name = line
                .trim_start()
                .strip_prefix("export ")
                .unwrap_or(line.trim_start())
                .split_once('=')
                .map(|(name, _)| name.trim());
            !updates.iter().any(|(key, _)| Some(*key) == name)
                && !removed.iter().any(|key| Some(*key) == name)
        })
        .map(str::to_string)
        .collect();
    kept.extend(updates.iter().map(|(name, val)| format!("{name}={val}")));
    format!("{}\n", kept.join("\n"))
}

/// The `.env` file Gemini CLI reads its connection from.
pub fn gemini_env(home: &Path) -> PathBuf {
    dir(home, "GEMINI_CLI_HOME", ".").join(".gemini/.env")
}

/// The folder OpenCode keeps its settings, instructions and skills in.
pub fn opencode_dir(home: &Path) -> PathBuf {
    let folder = dir(home, "OPENCODE_CONFIG_DIR", ".");
    if folder == home.join(".") {
        dir(home, "XDG_CONFIG_HOME", ".config").join("opencode")
    } else {
        folder
    }
}

/// The settings file OpenCode reads.
pub fn opencode_config(home: &Path) -> PathBuf {
    let folder = opencode_dir(home);
    let config = ["opencode.jsonc", "opencode.json", "config.json"]
        .iter()
        .map(|n| folder.join(n))
        .find(|p| p.exists())
        .unwrap_or_else(|| folder.join("opencode.json"));
    let path = dir(home, "OPENCODE_CONFIG", ".");
    if path == home.join(".") {
        config
    } else {
        path
    }
}

/// Model names Claude Code resolves itself, which keep working through the gateway.
fn claude_alias(model: &str) -> bool {
    let name = model.trim().to_ascii_lowercase();
    let name = name.strip_suffix("[1m]").unwrap_or(&name);
    matches!(
        name,
        "default" | "best" | "sonnet" | "opus" | "haiku" | "fable" | "opusplan"
    ) || name.starts_with("claude-")
}

pub struct Plan<'a> {
    pub tool: Tool,
    pub home: &'a Path,
    pub app: &'a Path,
    pub base: &'a str,
    pub key: &'a str,
    pub models: &'a [Model],
    pub forced: Option<&'a str>,
}

impl Plan<'_> {
    pub fn changes(&self) -> Result<Vec<Change>> {
        let Self {
            tool,
            home,
            app,
            base,
            key,
            models,
            forced,
        } = *self;
        let openai = format!("{base}/v1");
        let anthropic = format!("{base}/anthropic");
        let gemini = format!("{base}/gemini");
        let default = forced.or_else(|| models.first().map(|model| model.id.as_str()));
        let model_map: Map<_, _> = models.iter().map(|m| (m.id.clone(), json!({ "name": m.name(), "limit": { "context": m.context(), "output": m.output() } }))).collect();
        if tool.catalog && models.is_empty() {
            bail!("该 API Key 没有可配置的模型");
        }
        match tool.config() {
            "claude" => Ok(vec![data(
                dir(home, "CLAUDE_CONFIG_DIR", ".claude").join("settings.json"),
                |root| {
                    const MODELS: [&str; 7] = [
                        "ANTHROPIC_MODEL",
                        "ANTHROPIC_DEFAULT_SONNET_MODEL",
                        "ANTHROPIC_DEFAULT_OPUS_MODEL",
                        "ANTHROPIC_DEFAULT_HAIKU_MODEL",
                        "ANTHROPIC_DEFAULT_FABLE_MODEL",
                        "ANTHROPIC_SMALL_FAST_MODEL",
                        "CLAUDE_CODE_SUBAGENT_MODEL",
                    ];
                    let env = object(node(root, "env")?)?;
                    env.insert("ANTHROPIC_BASE_URL".into(), json!(anthropic));
                    env.insert("ANTHROPIC_AUTH_TOKEN".into(), json!(key));
                    // Anything left from another provider would win over, or travel with, the key.
                    for name in [
                        "ANTHROPIC_API_KEY",
                        "ANTHROPIC_CUSTOM_HEADERS",
                        "CLAUDE_CODE_OAUTH_TOKEN",
                        "CLAUDE_CODE_USE_BEDROCK",
                        "CLAUDE_CODE_USE_VERTEX",
                        "CLAUDE_CODE_USE_FOUNDRY",
                        "CLAUDE_CODE_USE_GATEWAY",
                        "CLAUDE_CODE_USE_MANTLE",
                        "CLAUDE_CODE_USE_ANTHROPIC_AWS",
                        "CLAUDE_CODE_USE_ANTHROPIC_GOOGLE_CLOUD",
                    ] {
                        env.remove(name);
                    }
                    if let Some(model) = forced {
                        for name in MODELS {
                            env.insert(name.into(), json!(model));
                        }
                    } else {
                        // Model names pinned for another provider do not exist on dlazy.
                        for name in MODELS {
                            env.remove(name);
                        }
                    }
                    let root = object(root)?;
                    root.remove("apiKeyHelper");
                    root.remove("modelOverrides");
                    if let Some(model) = forced {
                        root.insert("model".into(), json!(model));
                    } else if root
                        .get("model")
                        .is_some_and(|model| !model.as_str().is_some_and(claude_alias))
                    {
                        root.remove("model");
                    }
                    Ok(())
                },
            )?]),
            "codex" => {
                let codex = dir(home, "CODEX_HOME", ".codex");
                let login = codex_signed_in(&codex);
                Ok(vec![toml(codex.join("config.toml"), |root| {
                    codex_config(root, &openai, key, forced, login, models)
                })?])
            }
            "gemini" => {
                let path = dir(home, "GEMINI_CLI_HOME", ".").join(".gemini");
                Ok(vec![
                    edit(gemini_env(home), |raw| {
                        let mut values = vec![
                            ("GOOGLE_GEMINI_BASE_URL", gemini.as_str()),
                            ("GEMINI_API_KEY", key),
                        ];
                        // Other Google sign-in methods take priority over the API key.
                        let mut removed = vec![
                            "GOOGLE_API_KEY",
                            "GOOGLE_GENAI_USE_VERTEXAI",
                            "GOOGLE_GENAI_USE_GCA",
                        ];
                        match forced {
                            Some(model) => values.push(("GEMINI_MODEL", model)),
                            None => removed.push("GEMINI_MODEL"),
                        }
                        Ok(dotenv(raw, &values, &removed))
                    })?,
                    data(path.join("settings.json"), |root| {
                        node(node(root, "security")?, "auth")?["selectedType"] =
                            json!("gemini-api-key");
                        if let Some(model) = forced {
                            node(root, "model")?["name"] = json!(model);
                        }
                        Ok(())
                    })?,
                ])
            }
            "claude-desktop" => claude_desktop(home, &anthropic, key, models, forced),
            "opencode" => Ok(vec![data(opencode_config(home), |root| {
                fresh(
                    node(root, "provider")?,
                    "dlazy",
                    json!({ "npm": "@ai-sdk/openai-compatible", "name": "dlazy", "options": { "baseURL": openai, "apiKey": key }, "models": model_map }),
                )?;
                root["model"] = json!(format!("dlazy/{}", default.context("缺少模型")?));
                Ok(())
            })?]),
            "openclaw" => {
                let path = dir(home, "OPENCLAW_CONFIG_PATH", ".");
                let path = if path == home.join(".") {
                    dir(home, "OPENCLAW_STATE_DIR", ".openclaw").join("openclaw.json")
                } else {
                    path
                };
                Ok(vec![data(path, |root| {
                    let table = node(root, "models")?;
                    table["mode"] = json!("merge");
                    let entries: Vec<_> = models.iter().map(|m| json!({ "id": m.id, "name": m.name(), "input": ["text"], "contextWindow": m.context(), "maxTokens": m.output() })).collect();
                    fresh(
                        node(table, "providers")?,
                        "dlazy",
                        json!({ "baseUrl": openai, "apiKey": key, "api": "openai-completions", "models": entries }),
                    )?;
                    let defaults = node(node(root, "agents")?, "defaults")?;
                    let model_id = format!("dlazy/{}", default.context("缺少模型")?);
                    if defaults["model"].is_string() {
                        // OpenClaw accepts a string shorthand and an object with fallbacks.
                        defaults["model"] = json!({ "primary": model_id });
                    } else {
                        node(defaults, "model")?["primary"] = json!(model_id);
                    }
                    if let Some(list) = defaults.get_mut("models") {
                        for model in models {
                            object(list)?
                                .entry(format!("dlazy/{}", model.id))
                                .or_insert_with(|| json!({}));
                        }
                    }
                    Ok(())
                })?])
            }
            "hermes" => Ok(vec![data(
                dir(home, "HERMES_HOME", ".hermes").join("config.yaml"),
                |root| {
                    if let Some(old) = root.get("model").and_then(Value::as_str) {
                        root["model"] = json!({ "default": old });
                    }
                    let model = node(root, "model")?;
                    model["provider"] = json!("custom");
                    model["base_url"] = json!(openai);
                    model["api_key"] = json!(key);
                    if let Some(id) = forced.or_else(|| {
                        model
                            .get("default")
                            .and_then(Value::as_str)
                            .is_none()
                            .then_some(default)
                            .flatten()
                    }) {
                        model["default"] = json!(id);
                    }
                    Ok(())
                },
            )?]),
            "grokbuild" => Ok(vec![toml(
                dir(home, "GROK_HOME", ".grok").join("config.toml"),
                |root| {
                    let choice = default.context("缺少模型")?;
                    for (index, m) in models.iter().enumerate() {
                        let profile = if m.id == choice {
                            "dlazy".into()
                        } else {
                            format!("dlazy-{}", index + 1)
                        };
                        add_table(
                            table(root, "model")?,
                            &profile,
                            &[
                                ("model", value(m.id.as_str())),
                                ("name", value(m.name())),
                                ("api_key", value(key)),
                                ("base_url", value(openai.as_str())),
                                ("api_backend", value("responses")),
                                ("context_window", value(m.context() as i64)),
                            ],
                        )?;
                    }
                    let choices = table(root, "models")?;
                    choices.insert("default", value("dlazy"));
                    // Titles and summaries otherwise ask the gateway for Grok's built-in model.
                    if !choices.contains_key("session_summary") {
                        choices.insert("session_summary", value("dlazy"));
                    }
                    Ok(())
                },
            )?]),
            "pi" | "omp" => {
                let folder = if tool.id == "pi" {
                    dir(home, "PI_CODING_AGENT_DIR", ".pi/agent")
                } else {
                    omp_dir(home)?
                };
                let path = if tool.id == "pi" {
                    folder.join("models.json")
                } else if folder.join("models.yml").exists() {
                    folder.join("models.yml")
                } else if folder.join("models.yaml").exists() {
                    folder.join("models.yaml")
                } else if folder.join("models.json").exists() {
                    bail!("请先启动一次 Oh My Pi，完成旧版模型配置迁移");
                } else {
                    folder.join("models.yml")
                };
                Ok(vec![data(path, |root| {
                    let entries: Vec<_> = models.iter().map(|m| json!({ "id": m.id, "name": m.name(), "input": ["text"], "contextWindow": m.context(), "maxTokens": m.output() })).collect();
                    fresh(
                        node(root, "providers")?,
                        "dlazy",
                        json!({ "baseUrl": openai, "apiKey": key, "api": "openai-completions", "models": entries }),
                    )
                })?])
            }
            "dsh" => {
                let home = dir(home, "DSH_HOME", ".dsh");
                let entries: Vec<_> = models.iter().map(|m| json!({"id": m.id})).collect();
                let provider = json!({ "displayName": "dlazy", "apiKeyEnv": "DLAZY_API_KEY", "api": "openai-completions", "baseURL": openai, "compat": { "supportsDeveloperRole": false, "maxTokensField": "max_tokens" }, "models": entries });
                let config = edit(home.join("cordis.patch.yml"), |raw| {
                    let mut patches: Vec<Value> = if raw.trim().is_empty() {
                        Vec::new()
                    } else {
                        serde_yaml::from_str(raw).map_err(|_| {
                            anyhow::anyhow!(
                                "DeepSeek Harness 配置含有不兼容的 YAML 结构，原文件已保留"
                            )
                        })?
                    };
                    let index = patches.iter().position(|entry| entry["id"] == "llm-pi-ai");
                    let index = index.unwrap_or_else(|| {
                        patches.push(json!({"id":"llm-pi-ai","config":{}}));
                        patches.len() - 1
                    });
                    fresh(
                        node(node(&mut patches[index], "config")?, "providers")?,
                        "dlazy",
                        provider,
                    )?;
                    Ok(serde_yaml::to_string(&patches)?)
                })?;
                Ok(vec![
                    config,
                    data(home.join(".credentials.yaml"), |root| {
                        if root.get("version").is_none() {
                            root["version"] = json!(1);
                        }
                        fresh(node(root, "refs")?, "DLAZY_API_KEY", json!(key))
                    })?,
                ])
            }
            "mcode" => {
                let old = dir(home, "MAVIS_DATA_DIR", ".minimax");
                let folder = dir(home, "MINIMAX_DATA_DIR", ".minimax");
                let folder = if folder == home.join(".minimax") {
                    old
                } else {
                    folder
                };
                Ok(vec![data(folder.join("config.yaml"), |root| {
                    fresh(
                        node(root, "custom_provider")?,
                        "dlazy",
                        json!({ "name": "dlazy", "kind": "custom", "enabled": true, "api": "openai-completions", "options": { "baseURL": openai, "apiKey": key }, "models": model_map }),
                    )?;
                    root["defaultModel"] = json!(format!(
                        "custom_provider:dlazy/{}",
                        default.context("缺少模型")?
                    ));
                    Ok(())
                })?])
            }
            "kimi" => Ok(vec![toml(
                dir(home, "KIMI_CODE_HOME", ".kimi-code").join("config.toml"),
                |root| {
                    add_table(
                        table(root, "providers")?,
                        "dlazy",
                        &[
                            ("type", value("openai")),
                            ("base_url", value(openai.as_str())),
                            ("api_key", value(key)),
                        ],
                    )?;
                    for m in models {
                        add_table(
                            table(root, "models")?,
                            &format!("dlazy/{}", m.id),
                            &[
                                ("provider", value("dlazy")),
                                ("model", value(m.id.as_str())),
                                ("display_name", value(m.name())),
                                ("max_context_size", value(m.context() as i64)),
                            ],
                        )?;
                    }
                    root.insert(
                        "default_model",
                        value(format!("dlazy/{}", default.context("缺少模型")?)),
                    );
                    Ok(())
                },
            )?]),
            "agy" => {
                // Antigravity accepts Google credentials in its process environment.
                // Keep the override scoped to launches from dlazy.
                Ok(vec![
                    edit(app.join("agy.env"), |raw| {
                        if !raw.is_empty() {
                            bail!("Antigravity 的 dlazy 启动配置已存在");
                        }
                        let mut vals = vec![
                            ("GEMINI_API_KEY", key),
                            ("GOOGLE_GEMINI_BASE_URL", gemini.as_str()),
                        ];
                        if let Some(model) = forced {
                            vals.push(("DLAZY_AGY_MODEL", model));
                        }
                        Ok(dotenv("", &vals, &[]))
                    })?,
                    data(
                        app.join("agy-profile/antigravity-cli/settings.json"),
                        |root| {
                            root["modelProvider"] = json!("gemini");
                            Ok(())
                        },
                    )?,
                ])
            }
            "copilot" => {
                let path = dir(home, "COPILOT_PROVIDERS_CONFIG", ".");
                let path = if path == home.join(".") {
                    dir(home, "COPILOT_HOME", ".copilot").join("providers.json")
                } else {
                    path
                };
                Ok(vec![data(path, |root| {
                    append_unique(
                        root,
                        "providers",
                        "name",
                        json!({ "name": "dlazy", "type": "openai", "baseUrl": openai, "apiKey": key, "wireApi": "completions" }),
                    )?;
                    for (index, m) in models.iter().enumerate() {
                        let list = array(root, "models")?;
                        let id = format!("dlazy-{}", index + 1);
                        if list
                            .iter()
                            .any(|row| row["provider"] == "dlazy" && row["id"] == id)
                        {
                            bail!("Copilot 中已存在同名 dlazy 模型");
                        }
                        // Copilot needs room for the prompt beside the reply.
                        let context = m.context();
                        let output = if m.output() < context {
                            m.output()
                        } else {
                            context / 2
                        };
                        list.push(json!({ "provider": "dlazy", "id": id, "name": m.name(), "wireModel": m.id, "maxContextWindowTokens": context, "maxPromptTokens": context - output, "maxOutputTokens": output }));
                    }
                    Ok(())
                })?])
            }
            "codebuddy" | "workbuddy" => {
                let folder = if tool.id == "codebuddy" {
                    dir(home, "CODEBUDDY_CONFIG_DIR", ".codebuddy")
                } else {
                    let fallback = env::var("WORKBUDDY_DATA_FOLDER_NAME")
                        .ok()
                        .filter(|name| !name.trim().is_empty())
                        .unwrap_or_else(|| ".workbuddy".into());
                    let codebuddy = dir(home, "CODEBUDDY_CONFIG_DIR", &fallback);
                    env::var("WORKBUDDY_CONFIG_DIR")
                        .ok()
                        .filter(|path| !path.trim().is_empty())
                        .map(PathBuf::from)
                        .unwrap_or(codebuddy)
                };
                Ok(vec![edit(folder.join("models.json"), |raw| {
                    let mut root = parse(raw, false)?;
                    // WorkBuddy saves a bare model list in its desktop settings. Preserve
                    // that form and keep any existing object-form settings and whitelist.
                    let bare = tool.id == "workbuddy" && (raw.trim().is_empty() || root.is_array());
                    if root.is_array() {
                        root = json!({ "models": root });
                    }
                    for m in models {
                        append_unique(
                            &mut root,
                            "models",
                            "id",
                            json!({ "id": m.id, "name": m.name(), "vendor": if tool.id == "workbuddy" { "user" } else { "dlazy" }, "url": format!("{openai}/chat/completions"), "apiKey": key, "maxInputTokens": m.context(), "maxOutputTokens": m.output(), "supportsToolCall": true }),
                        )?;
                    }
                    // A filled list is a whitelist: models missing from it stay hidden.
                    if let Some(shown) = root
                        .get_mut("availableModels")
                        .and_then(Value::as_array_mut)
                        .filter(|shown| !shown.is_empty())
                    {
                        for m in models {
                            if !shown.iter().any(|id| id.as_str() == Some(&m.id)) {
                                shown.push(json!(m.id));
                            }
                        }
                    }
                    if bare {
                        print(&root["models"], false)
                    } else {
                        print(&root, false)
                    }
                })?])
            }
            "zcode" => Ok(vec![data(
                home.join(".zcode/v2/provider_config.json"),
                |root| {
                    match root.get("schemaVersion") {
                        None => root["schemaVersion"] = json!(1),
                        Some(v) if v == &json!(1) => {}
                        _ => bail!("ZCode 的配置版本不兼容"),
                    }
                    let config = node(root, "config")?;
                    object(config)?.entry("modelConfigRules").or_insert_with(
                        || json!({"providerModelRules": [], "manualProviderModelRules": []}),
                    );
                    let ids: Vec<_> = models.iter().map(|m| &m.id).collect();
                    append_unique(
                        node(config, "providerConfigRules")?,
                        "providerRules",
                        "providerId",
                        json!({ "providerId": "dlazy", "providerName": "dlazy", "enabled": true, "config": { "group": "standard-personal", "api": { "type": "openai-chat-completions", "baseUrl": openai }, "access": { "type": "api-key", "apiKey": key }, "personalModelIds": ids, "modelOrder": ids } }),
                    )
                },
            )?]),
            _ => bail!("此工具暂不支持写入配置"),
        }
    }
}

/// Whether `auth.json` in `codex` holds a ChatGPT sign-in that still works. Only read: the
/// sign-in stays exactly as it is.
///
/// A stored sign-in alone is not enough. Once its token has expired and can no longer be
/// renewed, `requires_openai_auth` makes the ChatGPT app stop at its sign-in page and never
/// send a request to dlazy, so only a token that has not expired counts.
fn codex_signed_in(codex: &Path) -> bool {
    codex_auth_usable(
        files::read(&codex.join("auth.json"))
            .ok()
            .flatten()
            .as_deref(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    )
}

fn codex_auth_usable(raw: Option<&str>, now: u64) -> bool {
    use base64::Engine;
    let Some(auth) = raw.and_then(|raw| serde_json::from_str::<Value>(raw).ok()) else {
        return false;
    };
    let expires = auth["tokens"]["access_token"]
        .as_str()
        .and_then(|token| token.split('.').nth(1))
        .and_then(|claims| {
            base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(claims.trim_end_matches('='))
                .ok()
        })
        .and_then(|claims| serde_json::from_slice::<Value>(&claims).ok())
        .and_then(|claims| claims["exp"].as_u64());
    expires.is_some_and(|exp| exp > now)
}

/// Brings `requires_openai_auth` of an applied dlazy provider in line with the ChatGPT
/// sign-in as it is now, right before Codex or the ChatGPT app starts. A sign-in can expire
/// after the key was applied, and one made later should show again. `records` holds the
/// restore records, which keep counting the file as untouched.
pub fn sync_codex_login(home: &Path, records: &Path) -> Result<()> {
    let codex = dir(home, "CODEX_HOME", ".codex");
    let login = codex_signed_in(&codex);
    files::amend(records, &codex.join("config.toml"), false, &|raw| {
        let mut doc: DocumentMut = raw
            .parse()
            .map_err(|_| anyhow::anyhow!("TOML 格式无效，原配置已保留"))?;
        if let Some(dlazy) = doc
            .get_mut("model_providers")
            .and_then(|providers| providers.get_mut("dlazy"))
            .and_then(Item::as_table_like_mut)
        {
            match login {
                true => dlazy.insert("requires_openai_auth", value(true)),
                false => dlazy.remove("requires_openai_auth"),
            };
        }
        Ok(doc.to_string())
    })
}

/// `login` tells whether a working ChatGPT sign-in is stored beside the config.
fn codex_config(
    root: &mut Table,
    openai: &str,
    key: &str,
    forced: Option<&str>,
    login: bool,
    models: &[Model],
) -> Result<()> {
    root.insert("model_provider", value("dlazy"));
    // Without a model Codex asks for its own built-in default, which dlazy may not serve, so
    // a model dlazy does not offer is swapped for the first one it does. dlazy accepts bare
    // OpenAI ids as well as `openai/` ones.
    let offered = |id: &str| {
        models
            .iter()
            .any(|m| m.id == id || m.id.strip_prefix("openai/") == Some(id))
    };
    let usable = |item: Option<&Item>| item.and_then(Item::as_str).is_some_and(offered);
    // Codex knows the bare OpenAI ids and warns about missing model details for the others.
    let fallback = models
        .first()
        .map(|m| m.id.strip_prefix("openai/").unwrap_or(&m.id));
    let mut fields = vec![
        ("name", value("dlazy")),
        ("base_url", value(openai)),
        ("wire_api", value("responses")),
        ("experimental_bearer_token", value(key)),
    ];
    // Requests always carry the key above. This flag only tells Codex and the ChatGPT app
    // whether to keep the existing sign-in: without it they would show the user as signed
    // out, and with it but no sign-in they would stop at the sign-in page.
    if login {
        fields.push(("requires_openai_auth", value(true)));
    }
    add_table(table(root, "model_providers")?, "dlazy", &fields)?;
    if let Some(model) = forced {
        root.insert("model", value(model));
        // `/review` otherwise keeps asking for a model of the previous provider.
        if root.contains_key("review_model") {
            root.insert("review_model", value(model));
        }
    } else if let Some(model) = fallback {
        if !usable(root.get("model")) {
            root.insert("model", value(model));
        }
        if root.contains_key("review_model") && !usable(root.get("review_model")) {
            root.insert("review_model", value(model));
        }
    }
    // An active profile overrides the top-level provider and model.
    let profile = root
        .get("profile")
        .and_then(Item::as_str)
        .map(str::to_owned);
    if let Some(active) = profile.as_deref().and_then(|name| {
        root.get_mut("profiles")
            .and_then(Item::as_table_like_mut)?
            .get_mut(name)
            .and_then(Item::as_table_like_mut)
    }) {
        if active.contains_key("model_provider") {
            active.insert("model_provider", value("dlazy"));
        }
        if active.contains_key("model") {
            let keep = forced.is_none() && usable(active.get("model"));
            if let Some(model) = forced.or(fallback).filter(|_| !keep) {
                active.insert("model", value(model));
            }
        }
    }
    Ok(())
}

fn omp_dir(home: &Path) -> Result<PathBuf> {
    let folder = env::var("PI_CONFIG_DIR")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| ".omp".into());
    let folder = home.join(folder.trim_start_matches(std::path::MAIN_SEPARATOR));
    if let Some(profile) = env::var("OMP_PROFILE")
        .ok()
        .or_else(|| env::var("PI_PROFILE").ok())
        .filter(|p| !p.is_empty() && p != "default")
    {
        if profile.len() > 64
            || !profile.as_bytes()[0].is_ascii_alphanumeric()
            || !profile
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            bail!("Oh My Pi 的配置名称无效");
        }
        return Ok(folder.join("profiles").join(profile).join("agent"));
    }
    Ok(dir(home, "PI_CODING_AGENT_DIR", ".omp/agent")
        .strip_prefix(home.join(".omp/agent"))
        .map(|_| folder.join("agent"))
        .unwrap_or_else(|_| dir(home, "PI_CODING_AGENT_DIR", ".omp/agent")))
}

pub fn claude_desktop_model(id: &str) -> bool {
    let id = id.strip_prefix("anthropic/").unwrap_or(id);
    [
        "claude-sonnet-",
        "claude-opus-",
        "claude-haiku-",
        "claude-fable-",
    ]
    .iter()
    .any(|prefix| {
        id.strip_prefix(prefix)
            .is_some_and(|suffix| !suffix.is_empty())
    })
}

fn claude_desktop(
    home: &Path,
    base: &str,
    key: &str,
    models: &[Model],
    forced: Option<&str>,
) -> Result<Vec<Change>> {
    if !cfg!(any(target_os = "macos", windows)) {
        bail!("Claude Desktop 的第三方配置目前适用于 macOS 和 Windows");
    }
    let parent = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        dir(home, "LOCALAPPDATA", "AppData/Local")
    };
    let normal = parent.join("Claude/claude_desktop_config.json");
    let third = parent.join("Claude-3p");
    let library = third.join("configLibrary");
    const ID: &str = "2ad1cb93-0f63-418b-b57b-6dd60e55da7f";
    let mut profile = json!({ "inferenceProvider": "gateway", "inferenceGatewayBaseUrl": base, "inferenceGatewayAuthScheme": "bearer", "inferenceGatewayApiKey": key, "disableDeploymentModeChooser": true, "coworkEgressAllowedHosts": ["*"] });
    if let Some(id) = forced {
        if !claude_desktop_model(id) {
            bail!("Claude Desktop 的直连模式仅支持 Claude 模型");
        }
        profile["inferenceModels"] = json!([{ "name": id }]);
    } else {
        // Claude Desktop starts with the first model: prefer Sonnet, and newer versions.
        let family = |id: &str| {
            ["sonnet", "opus", "fable", "haiku"]
                .iter()
                .position(|name| id.contains(name))
        };
        let mut ids: Vec<_> = models
            .iter()
            .map(|model| model.id.as_str())
            .filter(|id| claude_desktop_model(id))
            .collect();
        ids.sort_by(|left, right| {
            family(left)
                .cmp(&family(right))
                .then_with(|| right.cmp(left))
        });
        let entries: Vec<_> = ids
            .into_iter()
            .take(12)
            .map(|id| json!({ "name": id }))
            .collect();
        if !entries.is_empty() {
            profile["inferenceModels"] = json!(entries);
        }
    }
    Ok(vec![
        data(normal, |root| {
            root["deploymentMode"] = json!("3p");
            Ok(())
        })?,
        data(third.join("claude_desktop_config.json"), |root| {
            root["deploymentMode"] = json!("3p");
            Ok(())
        })?,
        edit(library.join(format!("{ID}.json")), |raw| {
            if !raw.is_empty() {
                bail!("Claude Desktop 中已存在 dlazy 配置");
            }
            Ok(serde_json::to_string_pretty(&profile)?)
        })?,
        data(library.join("_meta.json"), |root| {
            append_unique(root, "entries", "id", json!({ "id": ID, "name": "dlazy" }))?;
            root["appliedId"] = json!(ID);
            Ok(())
        })?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Backup;

    fn model() -> Model {
        Model {
            id: "anthropic/claude-sonnet-fixture".into(),
            name: Some("Fixture model".into()),
            mode: "chat".into(),
            supported_protocols: vec!["openai".into(), "anthropic".into(), "gemini".into()],
            context_window: Some(100000),
            max_output_tokens: Some(5000),
            created: None,
        }
    }

    #[test]
    fn json_with_comments_and_trailing_commas_is_read() -> Result<()> {
        let raw = "{\n  // my own provider\n  \"provider\": { \"mine\": { \"npm\": \"x\" }, },\n  theme: 'dark',\n}\n";
        let root = parse(raw, false)?;
        assert_eq!(
            root,
            json!({"provider": {"mine": {"npm": "x"}}, "theme": "dark"})
        );
        assert!(parse("{ not json", false).is_err());
        Ok(())
    }

    #[test]
    fn yaml_keeps_comments_around_the_keys_that_changed() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("config.yaml");
        let raw = "# my settings\ntheme: dark # keep\n\n# the model in use\nmodel:\n  provider: other\n  default: old\n\n# tools\ntoolsets:\n  - web\n";
        files::write(&path, Some(raw))?;
        let (_, _, after) = data(path.clone(), |root| {
            root["model"] = json!({"provider": "dlazy", "default": "new"});
            root["added"] = json!(true);
            Ok(())
        })?;
        assert_eq!(
            after,
            "# my settings\ntheme: dark # keep\n\n# the model in use\nmodel:\n  provider: dlazy\n  default: new\n\n# tools\ntoolsets:\n  - web\nadded: true\n"
        );
        // A layout the splice cannot follow is still written correctly, only without comments.
        files::write(&path, Some("{theme: dark, model: {default: old}} # flow\n"))?;
        let (_, _, after) = data(path, |root| {
            root["model"]["default"] = json!("new");
            Ok(())
        })?;
        let read: Value = serde_yaml::from_str(&after)?;
        assert_eq!(read, json!({"theme": "dark", "model": {"default": "new"}}));
        Ok(())
    }

    #[test]
    fn every_supported_adapter_builds_and_restores_a_config() -> Result<()> {
        // Ignore the test runner's own integration directories by using a clean environment.
        if [
            "CLAUDE_CONFIG_DIR",
            "CODEX_HOME",
            "GEMINI_CLI_HOME",
            "OPENCODE_CONFIG_DIR",
            "OPENCODE_CONFIG",
            "XDG_CONFIG_HOME",
            "OPENCLAW_CONFIG_PATH",
            "OPENCLAW_STATE_DIR",
            "HERMES_HOME",
            "GROK_HOME",
            "PI_CODING_AGENT_DIR",
            "DSH_HOME",
            "MINIMAX_DATA_DIR",
            "MAVIS_DATA_DIR",
            "KIMI_CODE_HOME",
            "COPILOT_HOME",
            "COPILOT_PROVIDERS_CONFIG",
            "CODEBUDDY_CONFIG_DIR",
            "WORKBUDDY_CONFIG_DIR",
            "LOCALAPPDATA",
        ]
        .iter()
        .any(|key| env::var_os(key).is_some())
        {
            return Ok(());
        }
        for tool in crate::tools::TOOLS {
            if tool.id == "claude-desktop" && !cfg!(any(target_os = "macos", windows)) {
                continue;
            }
            let dir = tempfile::tempdir()?;
            let home = dir.path();
            let path = home.join("journal.json");
            let changes = Plan {
                tool: *tool,
                home,
                app: home,
                key: "sk-dl-fixture",
                base: "https://dlazy.com",
                models: &[model()],
                forced: None,
            }
            .changes()
            .with_context(|| format!("{} fixture", tool.id))?;
            assert!(!changes.is_empty(), "{}", tool.id);
            assert!(changes.iter().all(|(path, _, _)| path.starts_with(home)));
            Backup::apply(&path, "key".into(), "team".into(), None, changes)?;
            Backup::load(&path)?.unwrap().restore(&path, false)?;
        }
        Ok(())
    }

    fn codex(before: &str, forced: Option<&str>, login: bool) -> Result<String> {
        let mut doc: DocumentMut = before.parse()?;
        codex_config(
            doc.as_table_mut(),
            "https://dlazy.com/v1",
            "sk-dl-fixture",
            forced,
            login,
            &[],
        )?;
        Ok(doc.to_string())
    }

    fn auth(exp: u64) -> String {
        use base64::Engine;
        let claims =
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(format!("{{\"exp\":{exp}}}"));
        json!({ "auth_mode": "chatgpt", "tokens": { "access_token": format!("h.{claims}.s"), "refresh_token": "r" } }).to_string()
    }

    #[test]
    fn codex_swaps_a_default_model_dlazy_does_not_serve() -> Result<()> {
        let served = |id: &str| Model {
            id: id.into(),
            ..model()
        };
        let models = [
            served("openai/gpt-fixture-2"),
            served("openai/gpt-fixture-1"),
        ];
        let run = |before: &str| -> Result<DocumentMut> {
            let mut doc: DocumentMut = before.parse()?;
            codex_config(
                doc.as_table_mut(),
                "https://dlazy.com/v1",
                "k",
                None,
                false,
                &models,
            )?;
            Ok(doc)
        };
        assert_eq!(run("")?["model"].as_str(), Some("gpt-fixture-2"));
        assert_eq!(
            run("model = \"gpt-unknown\"")?["model"].as_str(),
            Some("gpt-fixture-2")
        );
        // A bare OpenAI id that dlazy serves is kept as it is.
        assert_eq!(
            run("model = \"gpt-fixture-1\"")?["model"].as_str(),
            Some("gpt-fixture-1")
        );
        let doc = run("profile = \"p\"\n[profiles.p]\nmodel = \"gpt-unknown\"\n")?;
        assert_eq!(
            doc["profiles"]["p"]["model"].as_str(),
            Some("gpt-fixture-2")
        );
        Ok(())
    }

    #[test]
    fn codex_counts_only_a_sign_in_that_has_not_expired() {
        assert!(codex_auth_usable(Some(&auth(2_000)), 1_000));
        assert!(!codex_auth_usable(Some(&auth(1_000)), 2_000));
        assert!(!codex_auth_usable(Some("{\"OPENAI_API_KEY\":\"sk\"}"), 0));
        assert!(!codex_auth_usable(
            Some("{\"tokens\":{\"access_token\":\"opaque\"}}"),
            0
        ));
        assert!(!codex_auth_usable(None, 0));
    }

    #[test]
    fn launch_drops_and_restores_the_sign_in_flag_without_a_conflict() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (home, records) = (dir.path().join("home"), dir.path().join("records"));
        let folder = home.join(".codex");
        std::fs::create_dir_all(&folder)?;
        std::fs::create_dir_all(&records)?;
        if std::env::var_os("CODEX_HOME").is_some() {
            return Ok(());
        }
        let config = folder.join("config.toml");
        let before = "model = 'gpt-existing'\n";
        std::fs::write(&config, before)?;
        let applied = codex(before, None, true)?;
        let journal = records.join("restore-codex.json");
        files::Backup::apply(
            &journal,
            "k".into(),
            "t".into(),
            None,
            vec![(config.clone(), Some(before.into()), applied)],
        )?;

        std::fs::write(folder.join("auth.json"), auth(1))?;
        sync_codex_login(&home, &records)?;
        let now = std::fs::read_to_string(&config)?;
        assert!(!now.contains("requires_openai_auth"));
        assert!(now.contains("experimental_bearer_token"));
        assert!(!files::Backup::load(&journal)?.unwrap().conflict()?);

        std::fs::write(folder.join("auth.json"), auth(u64::MAX / 2))?;
        sync_codex_login(&home, &records)?;
        assert!(std::fs::read_to_string(&config)?.contains("requires_openai_auth = true"));
        files::Backup::load(&journal)?
            .unwrap()
            .restore(&journal, false)?;
        assert_eq!(std::fs::read_to_string(&config)?, before);
        Ok(())
    }

    #[test]
    fn codex_changes_provider_without_touching_chatgpt_auth_or_default_model() -> Result<()> {
        let before = "# original settings\nmodel = 'gpt-existing'\n";
        let after = codex(before, None, false)?;
        assert!(after.starts_with(before));
        assert!(after.contains("wire_api = \"responses\""));
        assert!(after.contains("experimental_bearer_token"));
        assert!(!after.contains("requires_openai_auth"));
        Ok(())
    }

    #[test]
    fn codex_keeps_a_chatgpt_sign_in_and_follows_the_active_profile() -> Result<()> {
        let before = "profile = 'work'\n[profiles.work]\nmodel_provider = 'other'\nmodel = 'old'\n[profiles.home]\nmodel_provider = 'other'\n";
        let doc: DocumentMut = codex(before, Some("openai/gpt-fixture"), true)?.parse()?;
        assert_eq!(doc["model_provider"].as_str(), Some("dlazy"));
        assert_eq!(doc["model"].as_str(), Some("openai/gpt-fixture"));
        assert_eq!(
            doc["model_providers"]["dlazy"]["requires_openai_auth"].as_bool(),
            Some(true)
        );
        assert_eq!(
            doc["profiles"]["work"]["model_provider"].as_str(),
            Some("dlazy")
        );
        assert_eq!(
            doc["profiles"]["work"]["model"].as_str(),
            Some("openai/gpt-fixture")
        );
        assert_eq!(
            doc["profiles"]["home"]["model_provider"].as_str(),
            Some("other")
        );
        let review = codex("review_model = 'old'\n", Some("openai/gpt-fixture"), false)?;
        assert!(review.contains("review_model = \"openai/gpt-fixture\""));
        assert!(codex("review_model = 'old'\n", None, false)?.contains("review_model = 'old'"));
        Ok(())
    }

    #[test]
    fn claude_drops_settings_left_by_another_provider() -> Result<()> {
        let dir = tempfile::tempdir()?;
        if env::var_os("CLAUDE_CONFIG_DIR").is_some() {
            return Ok(());
        }
        let settings = dir.path().join(".claude/settings.json");
        files::write(
            &settings,
            Some(
                r#"{"model":"opus[1m]","apiKeyHelper":"/bin/key","permissions":{"allow":["Bash"]},"env":{"ANTHROPIC_API_KEY":"old","ANTHROPIC_MODEL":"other-model","CLAUDE_CODE_USE_BEDROCK":"1","EDITOR":"vim"}}"#,
            ),
        )?;
        let changes = Plan {
            tool: crate::tools::find("claude")?,
            home: dir.path(),
            app: dir.path(),
            key: "sk-dl-fixture",
            base: "https://dlazy.com",
            models: &[],
            forced: None,
        }
        .changes()?;
        let after: Value = serde_json::from_str(&changes[0].2)?;
        assert_eq!(
            after,
            json!({
                "model": "opus[1m]",
                "permissions": {"allow": ["Bash"]},
                "env": {
                    "ANTHROPIC_BASE_URL": "https://dlazy.com/anthropic",
                    "ANTHROPIC_AUTH_TOKEN": "sk-dl-fixture",
                    "EDITOR": "vim"
                }
            })
        );
        Ok(())
    }

    #[test]
    fn workbuddy_reads_the_old_model_list_and_fills_the_whitelist() -> Result<()> {
        if env::var_os("WORKBUDDY_CONFIG_DIR").is_some()
            || env::var_os("CODEBUDDY_CONFIG_DIR").is_some()
        {
            return Ok(());
        }
        for (tool, folder, before) in [
            ("workbuddy", ".workbuddy", r#"[{"id":"mine"}]"#),
            (
                "codebuddy",
                ".codebuddy",
                r#"{"models":[{"id":"mine"}],"availableModels":["mine"]}"#,
            ),
        ] {
            let dir = tempfile::tempdir()?;
            files::write(&dir.path().join(folder).join("models.json"), Some(before))?;
            let changes = Plan {
                tool: crate::tools::find(tool)?,
                home: dir.path(),
                app: dir.path(),
                key: "sk-dl-fixture",
                base: "https://dlazy.com",
                models: &[model()],
                forced: None,
            }
            .changes()?;
            let after: Value = serde_json::from_str(&changes[0].2)?;
            let list = if tool == "workbuddy" {
                &after
            } else {
                &after["models"]
            };
            let ids: Vec<_> = list
                .as_array()
                .unwrap()
                .iter()
                .map(|row| row["id"].as_str().unwrap())
                .collect();
            assert_eq!(ids, ["mine", "anthropic/claude-sonnet-fixture"], "{tool}");
            if tool == "workbuddy" {
                assert_eq!(list[1]["vendor"], "user");
            }
            if tool == "codebuddy" {
                assert_eq!(
                    after["availableModels"],
                    json!(["mine", "anthropic/claude-sonnet-fixture"])
                );
            } else {
                assert!(after.get("availableModels").is_none());
            }
        }
        Ok(())
    }
}
