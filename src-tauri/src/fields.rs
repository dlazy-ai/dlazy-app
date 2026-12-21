//! Reads a tool's settings by what they say rather than by their exact bytes. Tools such as
//! Codex and the ChatGPT app rewrite their own config on update, on start or when a setting
//! changes, so the file rarely stays byte for byte as dLazy left it. What matters is whether
//! the values dLazy put in are still there, and taking them out again should leave
//! everything else the tool wrote in place.

use crate::adapters;
use anyhow::{bail, Context, Result};
use serde_json::{Map, Value};
use std::path::Path;
use toml_edit::{DocumentMut, Item, Table};

#[derive(Clone, Copy, PartialEq)]
enum Format {
    Json,
    Yaml,
    Toml,
    Env,
}

fn format(path: &Path) -> Format {
    match path.extension().and_then(|ex| ex.to_str()) {
        Some("toml") => Format::Toml,
        Some("yaml" | "yml") => Format::Yaml,
        Some("env") => Format::Env,
        _ => Format::Json,
    }
}

/// One thing dLazy changed in a file.
#[derive(Debug)]
enum Step {
    /// The value at `path` went from `before` to `after`. `None` means the key was absent.
    Set {
        path: Vec<String>,
        before: Option<Value>,
        after: Option<Value>,
    },
    /// `item` was added to (or, when `added` is false, taken out of) the list at `path`.
    Item {
        path: Vec<String>,
        item: Value,
        added: bool,
    },
}

fn parse(format: Format, raw: &str) -> Result<Value> {
    match format {
        Format::Json => adapters::parse(raw, false),
        Format::Yaml => adapters::parse(raw, true),
        Format::Toml => {
            let doc: DocumentMut = raw.parse().context("TOML 格式无效")?;
            Ok(table_json(doc.as_table()))
        }
        Format::Env => Ok(Value::Object(
            raw.lines()
                .filter_map(|line| {
                    let line = line.trim_start();
                    let line = line.strip_prefix("export ").unwrap_or(line);
                    if line.starts_with('#') {
                        return None;
                    }
                    let (name, val) = line.split_once('=')?;
                    Some((name.trim().to_owned(), Value::String(val.to_owned())))
                })
                .collect(),
        )),
    }
}

fn table_json(table: &Table) -> Value {
    Value::Object(
        table
            .iter()
            .filter_map(|(key, item)| Some((key.to_owned(), item_json(item)?)))
            .collect(),
    )
}

fn item_json(item: &Item) -> Option<Value> {
    match item {
        Item::None => None,
        Item::Value(v) => Some(value_json(v)),
        Item::Table(t) => Some(table_json(t)),
        Item::ArrayOfTables(list) => Some(Value::Array(list.iter().map(table_json).collect())),
    }
}

fn value_json(v: &toml_edit::Value) -> Value {
    use toml_edit::Value as T;
    match v {
        T::String(s) => Value::String(s.value().clone()),
        T::Integer(i) => Value::from(*i.value()),
        T::Float(f) => Value::from(*f.value()),
        T::Boolean(b) => Value::Bool(*b.value()),
        T::Datetime(d) => Value::String(d.value().to_string()),
        T::Array(list) => Value::Array(list.iter().map(value_json).collect()),
        T::InlineTable(t) => Value::Object(
            t.iter()
                .map(|(key, v)| (key.to_owned(), value_json(v)))
                .collect(),
        ),
    }
}

fn json_value(v: &Value) -> Result<toml_edit::Value> {
    Ok(match v {
        Value::String(s) => s.as_str().into(),
        Value::Bool(b) => (*b).into(),
        Value::Number(n) => match n.as_i64() {
            Some(i) => i.into(),
            None => n.as_f64().context("TOML 不支持该数值")?.into(),
        },
        Value::Array(list) => {
            toml_edit::Value::Array(list.iter().map(json_value).collect::<Result<_>>()?)
        }
        Value::Object(map) => {
            let mut table = toml_edit::InlineTable::new();
            for (key, v) in map {
                table.insert(key, json_value(v)?);
            }
            toml_edit::Value::InlineTable(table)
        }
        Value::Null => bail!("TOML 不支持空值"),
    })
}

fn json_item(v: &Value) -> Result<Item> {
    match v {
        Value::Object(map) => {
            let mut table = Table::new();
            for (key, v) in map {
                table.insert(key, json_item(v)?);
            }
            Ok(Item::Table(table))
        }
        v => Ok(Item::Value(json_value(v)?)),
    }
}

fn steps(before: &Value, after: &Value) -> Vec<Step> {
    let mut out = Vec::new();
    walk(&mut Vec::new(), Some(before), Some(after), &mut out);
    out
}

fn walk(path: &mut Vec<String>, before: Option<&Value>, after: Option<&Value>, out: &mut Vec<Step>) {
    match (before, after) {
        (Some(Value::Object(b)), Some(Value::Object(a))) => {
            for key in b.keys().chain(a.keys().filter(|key| !b.contains_key(*key))) {
                path.push(key.clone());
                walk(path, b.get(key), a.get(key), out);
                path.pop();
            }
        }
        // Lists are read as sets: other entries may come and go around the ones dLazy added.
        (Some(Value::Array(b)), Some(Value::Array(a))) if b != a => {
            for item in a.iter().filter(|item| !b.contains(item)) {
                out.push(Step::Item { path: path.clone(), item: item.clone(), added: true });
            }
            for item in b.iter().filter(|item| !a.contains(item)) {
                out.push(Step::Item { path: path.clone(), item: item.clone(), added: false });
            }
        }
        (b, a) if b == a => {}
        (b, a) => out.push(Step::Set {
            path: path.clone(),
            before: b.cloned(),
            after: a.cloned(),
        }),
    }
}

fn get<'a>(root: &'a Value, path: &[String]) -> Option<&'a Value> {
    path.iter().try_fold(root, |node, key| node.as_object()?.get(key))
}

/// `current` still carries everything in `wanted`. A table dLazy added may have gained
/// fields from the tool since; those do not undo the connection.
fn covers(current: Option<&Value>, wanted: Option<&Value>) -> bool {
    match (current, wanted) {
        (Some(Value::Object(c)), Some(Value::Object(w))) => {
            w.iter().all(|(key, v)| covers(c.get(key), Some(v)))
        }
        (c, w) => c == w,
    }
}

/// How a value dLazy wrote is read back.
#[derive(Clone, Copy, PartialEq)]
enum Rule {
    /// Has to stay exactly as written: the endpoint, the key, the provider in use.
    Strict,
    /// A choice dLazy only filled in, such as the model. The tool's own picker changes it
    /// all the time and the requests still go through dLazy, so it is not checked, and a
    /// value changed since is kept on restore.
    Free,
    /// A selection that has to keep naming dLazy's provider, whichever model it picks.
    Prefix(&'static str),
}

/// The values of `tool`'s files that are not [`Rule::Strict`]. `*` stands for any key.
/// Like asale-client's `points_at_proxy`, what counts is whether the tool still sends its
/// requests to dLazy, not whether every byte dLazy wrote is still there.
fn rules(tool: &str) -> &'static [(&'static [&'static str], Rule)] {
    use Rule::{Free, Prefix};
    match tool {
        "codex" => &[
            (&["model"], Free),
            (&["review_model"], Free),
            (&["profiles", "*", "model"], Free),
            (&["model_catalog_json"], Free),
        ],
        "claude" => &[
            (&["model"], Free),
            (&["modelOverrides"], Free),
            (&["env", "ANTHROPIC_MODEL"], Free),
            (&["env", "ANTHROPIC_DEFAULT_SONNET_MODEL"], Free),
            (&["env", "ANTHROPIC_DEFAULT_OPUS_MODEL"], Free),
            (&["env", "ANTHROPIC_DEFAULT_HAIKU_MODEL"], Free),
            (&["env", "ANTHROPIC_DEFAULT_FABLE_MODEL"], Free),
            (&["env", "ANTHROPIC_SMALL_FAST_MODEL"], Free),
            (&["env", "CLAUDE_CODE_SUBAGENT_MODEL"], Free),
        ],
        "opencode" => &[(&["model"], Prefix("dlazy/"))],
        "openclaw" => &[
            (&["agents", "defaults", "model", "primary"], Prefix("dlazy/")),
            (&["agents", "defaults", "models", "*"], Free),
            (&["models", "mode"], Free),
        ],
        "hermes" => &[(&["model", "default"], Free)],
        "grokbuild" => &[
            (&["models", "default"], Prefix("dlazy")),
            (&["models", "session_summary"], Free),
        ],
        "mcode" => &[(&["defaultModel"], Prefix("custom_provider:dlazy/"))],
        "kimi" => &[(&["default_model"], Prefix("dlazy/"))],
        "codebuddy" | "workbuddy" => &[(&["availableModels"], Free)],
        _ => &[],
    }
}

fn rule(tool: &str, path: &[String]) -> Rule {
    rules(tool)
        .iter()
        .find(|(pattern, _)| {
            pattern.len() == path.len()
                && pattern.iter().zip(path).all(|(p, key)| *p == "*" || p == key)
        })
        .map_or(Rule::Strict, |(_, rule)| *rule)
}

fn named(v: Option<&Value>, prefix: &str) -> bool {
    v.and_then(Value::as_str).is_some_and(|v| v.starts_with(prefix))
}

/// Checks a tool makes beyond the values dLazy wrote: settings that override them.
fn routed(tool: &str, current: &Value) -> bool {
    match tool {
        // An active profile with its own provider wins over the top-level one.
        "codex" => current
            .get("profile")
            .and_then(Value::as_str)
            .and_then(|name| current.get("profiles")?.get(name)?.get("model_provider"))
            .is_none_or(|provider| provider.as_str() == Some("dlazy")),
        _ => true,
    }
}

fn holds(tool: &str, steps: &[Step], current: &Value) -> bool {
    routed(tool, current)
        && steps.iter().all(|step| match step {
            Step::Set { path, after, .. } => match rule(tool, path) {
                Rule::Strict => covers(get(current, path), after.as_ref()),
                Rule::Free => true,
                Rule::Prefix(prefix) => named(get(current, path), prefix),
            },
            Step::Item { path, item, added } => {
                rule(tool, path) == Rule::Free || {
                    let list = get(current, path).and_then(Value::as_array);
                    list.is_some_and(|list| list.contains(item)) == *added
                }
            }
        })
}

/// The steps to take back out of `current`. A choice the tool has changed since is the
/// user's now and stays; one still naming dLazy goes, since it means nothing without it.
fn owned<'a>(tool: &str, steps: &'a [Step], current: &Value) -> Vec<&'a Step> {
    steps
        .iter()
        .filter(|step| match step {
            Step::Set { path, after, .. } => match rule(tool, path) {
                Rule::Strict => true,
                Rule::Free => get(current, path) == after.as_ref(),
                Rule::Prefix(prefix) => named(get(current, path), prefix),
            },
            Step::Item { .. } => true,
        })
        .collect()
}

fn set(root: &mut Value, path: &[String], v: Option<Value>) -> Result<()> {
    let Some((last, parents)) = path.split_last() else {
        *root = v.unwrap_or_else(|| Value::Object(Map::new()));
        return Ok(());
    };
    let mut node = root;
    for key in parents {
        let map = node.as_object_mut().context("配置结构与当前版本不兼容")?;
        node = map.entry(key).or_insert_with(|| Value::Object(Map::new()));
    }
    let map = node.as_object_mut().context("配置结构与当前版本不兼容")?;
    match v {
        Some(v) => {
            map.insert(last.clone(), v);
        }
        None => {
            map.remove(last);
        }
    }
    Ok(())
}

fn revert(steps: &[&Step], current: &Value) -> Result<Value> {
    let mut out = current.clone();
    for step in steps {
        match step {
            Step::Set { path, before, .. } => {
                if before.is_some() || get(&out, path).is_some() {
                    set(&mut out, path, before.clone())?;
                }
            }
            Step::Item { path, item, added } => {
                let mut list = get(&out, path).and_then(Value::as_array).cloned().unwrap_or_default();
                if *added {
                    list.retain(|entry| entry != item);
                } else if !list.contains(item) {
                    list.push(item.clone());
                }
                set(&mut out, path, Some(Value::Array(list)))?;
            }
        }
    }
    Ok(out)
}

/// Takes the steps out of a TOML file in place, so comments and layout stay as the tool left
/// them.
fn revert_toml(steps: &[&Step], raw: &str) -> Result<String> {
    let mut doc: DocumentMut = raw.parse().context("TOML 格式无效")?;
    for step in steps {
        let Step::Set { path, before, .. } = step else {
            bail!("TOML 中的列表无法单独恢复");
        };
        let Some((last, parents)) = path.split_last() else {
            bail!("TOML 配置结构不兼容");
        };
        let mut node = doc.as_table_mut() as &mut dyn toml_edit::TableLike;
        for key in parents {
            if !node.contains_key(key) {
                if before.is_none() {
                    break;
                }
                let mut table = Table::new();
                table.set_implicit(true);
                node.insert(key, Item::Table(table));
            }
            node = node
                .get_mut(key)
                .and_then(Item::as_table_like_mut)
                .context("TOML 配置结构不兼容")?;
        }
        if node.get(last).is_none() && before.is_none() {
            continue;
        }
        match before {
            Some(v) => {
                let fresh = json_item(v)?;
                // Keep the key's own decoration when only its value changes.
                match (node.get_mut(last), fresh) {
                    (Some(Item::Value(old)), Item::Value(mut new)) => {
                        *new.decor_mut() = old.decor().clone();
                        *old = new;
                    }
                    (_, fresh) => {
                        node.insert(last, fresh);
                    }
                }
            }
            None => {
                node.remove(last);
            }
        }
    }
    Ok(doc.to_string())
}

fn empty(v: &Value) -> bool {
    v.as_object().is_some_and(Map::is_empty)
}

/// Whether `tool` still goes through dLazy: the settings dLazy wrote (the change from
/// `before` to `applied`) are still in `current`, read by meaning and by [`rules`]. A file
/// that no longer reads counts as not.
pub fn intact(tool: &str, path: &Path, before: Option<&str>, applied: &str, current: Option<&str>) -> bool {
    let format = format(path);
    let read = |raw: Option<&str>| parse(format, raw.unwrap_or_default()).ok();
    let (Some(b), Some(a), Some(c)) = (read(before), read(Some(applied)), current.and_then(|raw| read(Some(raw)))) else {
        return false;
    };
    holds(tool, &steps(&b, &a), &c)
}

/// The file as it should be once dLazy's settings are taken out of `current`, keeping what
/// the tool itself changed meanwhile. `None` inside means the file is to be removed. Gives
/// nothing when the settings are no longer intact, so a restore would undo someone else's.
pub fn undo(
    tool: &str,
    path: &Path,
    before: Option<&str>,
    applied: &str,
    current: Option<&str>,
) -> Option<Option<String>> {
    if !intact(tool, path, before, applied, current) {
        return None;
    }
    let format = format(path);
    let raw = current?;
    let b = parse(format, before.unwrap_or_default()).ok()?;
    let a = parse(format, applied).ok()?;
    let c = parse(format, raw).ok()?;
    let all = steps(&b, &a);
    let steps = owned(tool, &all, &c);
    let result = revert(&steps, &c).ok()?;
    if before.is_none() && empty(&result) {
        return Some(None);
    }
    let text = match format {
        Format::Json => adapters::print(&result, false).ok()?,
        Format::Yaml => adapters::splice_yaml(raw, &c, &result)
            .or_else(|| adapters::print(&result, true).ok())?,
        Format::Toml => revert_toml(&steps, raw).ok()?,
        Format::Env => {
            let (c, r) = (c.as_object()?, result.as_object()?);
            let updates: Vec<_> = r
                .iter()
                .filter(|(key, v)| c.get(*key) != Some(*v))
                .filter_map(|(key, v)| Some((key.as_str(), v.as_str()?)))
                .collect();
            let removed: Vec<_> = c.keys().filter(|key| !r.contains_key(*key)).map(String::as_str).collect();
            adapters::dotenv(raw, &updates, &removed)
        }
    };
    // Only trust a result that reads back as intended.
    (parse(format, &text).ok()? == result).then_some(Some(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEFORE: &str = "model = \"gpt-5\"\nmodel_provider = \"asale\"\n\n[shell_environment_policy.set]\nA = \"1\"\n\n[model_providers.asale]\nname = \"asale\"\n";
    const APPLIED: &str = "model = \"gpt-5\"\nmodel_provider = \"dlazy\"\n\n[shell_environment_policy.set]\nA = \"1\"\n\n[model_providers.asale]\nname = \"asale\"\n\n[model_providers.dlazy]\nname = \"dlazy\"\nbase_url = \"https://dlazy.com/v1\"\n";

    #[test]
    fn codex_edits_beside_the_provider_keep_it_connected_and_survive_restoring() {
        let path = Path::new("config.toml");
        // The ChatGPT app adds its own settings and reorders nothing else.
        let current = APPLIED.replace("A = \"1\"\n", "A = \"1\"\nSKY_ENABLE_AUDIO = \"1\" # audio\n");
        assert!(intact("codex", path, Some(BEFORE), APPLIED, Some(&current)));
        let restored = undo("codex", path, Some(BEFORE), APPLIED, Some(&current)).unwrap().unwrap();
        assert!(restored.contains("model_provider = \"asale\""));
        assert!(restored.contains("SKY_ENABLE_AUDIO = \"1\" # audio"));
        assert!(!restored.contains("dlazy"));
    }

    #[test]
    fn switching_the_provider_away_is_not_connected() {
        let path = Path::new("config.toml");
        let current = APPLIED.replace("model_provider = \"dlazy\"", "model_provider = \"openai\"");
        assert!(!intact("codex", path, Some(BEFORE), APPLIED, Some(&current)));
        assert!(undo("codex", path, Some(BEFORE), APPLIED, Some(&current)).is_none());
        assert!(!intact("test", path, Some(BEFORE), APPLIED, None));
        assert!(!intact("test", path, Some(BEFORE), APPLIED, Some("not = [toml")));
    }

    #[test]
    fn picking_another_model_keeps_codex_connected_and_the_pick() {
        let path = Path::new("config.toml");
        let applied = APPLIED.replace("model = \"gpt-5\"", "model = \"gpt-5.5\"");
        // The ChatGPT app's model picker writes `model`; requests still go to dLazy.
        let current = APPLIED.replace("model = \"gpt-5\"", "model = \"gpt-6\"");
        assert!(intact("codex", path, Some(BEFORE), &applied, Some(&current)));
        // Strict reading, for a tool without rules, calls the same edit a conflict.
        assert!(!intact("test", path, Some(BEFORE), &applied, Some(&current)));
        let restored = undo("codex", path, Some(BEFORE), &applied, Some(&current)).unwrap().unwrap();
        assert!(restored.contains("model = \"gpt-6\""));
        assert!(restored.contains("model_provider = \"asale\""));
        // dLazy's own pick, still in place, goes back to what it was.
        let restored = undo("codex", path, Some(BEFORE), &applied, Some(&applied)).unwrap().unwrap();
        assert!(restored.contains("model = \"gpt-5\""));
    }

    #[test]
    fn an_active_codex_profile_with_another_provider_wins() {
        let path = Path::new("config.toml");
        let current = format!("profile = \"work\"\n{APPLIED}\n[profiles.work]\nmodel_provider = \"openai\"\n");
        assert!(!intact("codex", path, Some(BEFORE), APPLIED, Some(&current)));
        let current = current.replace("model_provider = \"openai\"", "model_provider = \"dlazy\"");
        assert!(intact("codex", path, Some(BEFORE), APPLIED, Some(&current)));
    }

    #[test]
    fn a_selection_has_to_keep_naming_dlazy() {
        let path = Path::new("opencode.json");
        let before = r#"{"model":"openai/gpt-5"}"#;
        let applied = r#"{"model":"dlazy/a","provider":{"dlazy":{"options":{"baseURL":"u"}}}}"#;
        let moved = r#"{"model":"dlazy/b","provider":{"dlazy":{"options":{"baseURL":"u"}}}}"#;
        assert!(intact("opencode", path, Some(before), applied, Some(moved)));
        let restored = undo("opencode", path, Some(before), applied, Some(moved)).unwrap().unwrap();
        assert_eq!(serde_json::from_str::<Value>(&restored).unwrap(), serde_json::json!({"model":"openai/gpt-5"}));
        let away = r#"{"model":"openai/gpt-6","provider":{"dlazy":{"options":{"baseURL":"u"}}}}"#;
        assert!(!intact("opencode", path, Some(before), applied, Some(away)));
    }

    #[test]
    fn json_lists_and_created_files() {
        let path = Path::new("providers.json");
        let before = r#"{"providers":[{"name":"mine"}]}"#;
        let applied = r#"{"providers":[{"name":"mine"},{"name":"dlazy"}],"theme":"x"}"#;
        let current = r#"{"providers":[{"name":"other"},{"name":"mine"},{"name":"dlazy"}],"theme":"x","font":2}"#;
        assert!(intact("test", path, Some(before), applied, Some(current)));
        let restored: Value = serde_json::from_str(&undo("test", path, Some(before), applied, Some(current)).unwrap().unwrap()).unwrap();
        assert_eq!(restored, serde_json::json!({"providers":[{"name":"other"},{"name":"mine"}],"font":2}));

        // A file dLazy created goes away again, unless the tool has put its own things in.
        let created = Path::new("profile.json");
        assert_eq!(undo("test", created, None, r#"{"k":1}"#, Some("{\"k\":1, \"n\":0}")), Some(Some("{\n  \"n\": 0\n}\n".into())));
        assert_eq!(undo("test", created, None, r#"{"k":1}"#, Some("{\"k\": 1}")), Some(None));
    }

    #[test]
    fn removed_keys_must_stay_removed() {
        let path = Path::new("settings.json");
        let before = r#"{"env":{"ANTHROPIC_API_KEY":"old"}}"#;
        let applied = r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-dl"}}"#;
        assert!(!intact("test", path, Some(before), applied, Some(r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-dl","ANTHROPIC_API_KEY":"old"}}"#)));
        let restored = undo("test", path, Some(before), applied, Some(r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-dl","X":"1"}}"#)).unwrap().unwrap();
        assert_eq!(serde_json::from_str::<Value>(&restored).unwrap(), serde_json::json!({"env":{"ANTHROPIC_API_KEY":"old","X":"1"}}));
    }

    #[test]
    fn env_files() {
        let path = Path::new("agy.env");
        let applied = "GEMINI_API_KEY=sk\nGOOGLE_GEMINI_BASE_URL=https://dlazy.com/gemini\n";
        assert!(intact("test", path, None, applied, Some(&format!("{applied}EXTRA=1\n"))));
        assert_eq!(undo("test", path, None, applied, Some(&format!("{applied}EXTRA=1\n"))), Some(Some("EXTRA=1\n".into())));
        assert!(!intact("test", path, None, applied, Some("GEMINI_API_KEY=other\n")));
    }
}
