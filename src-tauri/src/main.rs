#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adapters;
mod files;
mod tools;
mod tray;

use adapters::{Model, Plan};
use anyhow::{bail, Context, Result};
use rand::RngCore;
use reqwest::{Method, StatusCode, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, State, WindowEvent};
use uuid::Uuid;

type Reply<T> = Result<T, String>;

struct Pending {
    verifier: String,
    deadline: Instant,
}
struct Desktop {
    http: reqwest::Client,
    base: String,
    home: PathBuf,
    dir: PathBuf,
    login: tokio::sync::Mutex<Option<Pending>>,
    session: Mutex<Option<String>>,
    operations: tokio::sync::Mutex<()>,
}

impl Desktop {
    fn new(dir: PathBuf) -> Result<Self> {
        let base = if cfg!(debug_assertions) {
            std::env::var("DLAZY_DESKTOP_ORIGIN").unwrap_or_else(|_| "https://dlazy.com".into())
        } else {
            "https://dlazy.com".into()
        };
        let parsed = Url::parse(&base)?;
        let local = parsed.scheme() == "http"
            && matches!(parsed.host_str(), Some("127.0.0.1" | "localhost"));
        if (parsed.scheme() != "https" && !local)
            || parsed.path() != "/"
            || parsed.query().is_some()
            || parsed.fragment().is_some()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            bail!("无效的 dlazy 网站地址");
        }
        // Stay signed in between launches. The token is a revocable, desktop-only session.
        let saved = files::read(&dir.join(SESSION_FILE))
            .ok()
            .flatten()
            .map(|token| token.trim().to_owned())
            .filter(|token| token.len() == 43);
        Ok(Self {
            http: reqwest::Client::builder()
                .user_agent(format!("dlazy-desktop/{}", env!("CARGO_PKG_VERSION")))
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(20))
                .build()?,
            base: base.trim_end_matches('/').into(),
            home: dirs::home_dir().context("无法找到用户目录")?,
            dir,
            login: Default::default(),
            session: Mutex::new(saved),
            operations: Default::default(),
        })
    }

    /// Replaces the session when it is still `expected`, in memory and on disk.
    fn remember(&self, expected: Option<&Option<String>>, token: Option<&str>) {
        let mut active = self.session.lock().expect("session lock");
        if expected.is_some_and(|expected| expected != &*active) {
            return;
        }
        *active = token.map(str::to_owned);
        // A failed write only means signing in again after the next launch.
        let _ = files::write(&self.dir.join(SESSION_FILE), token);
    }

    async fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        private: bool,
    ) -> Reply<Value> {
        let mut req = self.http.request(method, format!("{}{path}", self.base));
        let token = if private {
            Some(
                self.session
                    .lock()
                    .expect("session lock")
                    .clone()
                    .ok_or_else(|| "请先登录".to_string())?,
            )
        } else {
            None
        };
        if let Some(token) = &token {
            req = req.bearer_auth(token);
        }
        if let Some(body) = body {
            req = req.json(&body);
        }
        let response = req
            .send()
            .await
            .map_err(|_| "无法连接 dlazy，请检查网络后重试".to_string())?;
        let status = response.status();
        if status == StatusCode::UNAUTHORIZED && private {
            self.remember(Some(&token), None);
            return Err("登录已过期，请重新登录".into());
        }
        let body: Value = response
            .json()
            .await
            .map_err(|_| format!("dlazy 返回了无法读取的响应（{status}）"))?;
        if status.is_success() {
            Ok(body)
        } else {
            Err(body["error"]["message"]
                .as_str()
                .unwrap_or("dlazy 请求失败")
                .into())
        }
    }
}

const SESSION_FILE: &str = "session";

/// Tools that read the same configuration share one restore record.
fn journal(dir: &Path, tool: tools::Tool) -> PathBuf {
    dir.join(format!("restore-{}.json", tool.config()))
}

fn message(error: anyhow::Error) -> String {
    format!("{error:#}")
}

#[tauri::command]
async fn start_login(state: State<'_, Desktop>) -> Reply<()> {
    let mut pending = state.login.lock().await;
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let verifier: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let challenge = files::hash(&verifier);
    state
        .request(
            Method::POST,
            "/api/desktop/login/start",
            Some(json!({"challenge": challenge})),
            false,
        )
        .await?;
    open::that_detached(format!("{}/auth/desktop?challenge={challenge}", state.base))
        .map_err(|_| "无法打开系统浏览器".to_string())?;
    *pending = Some(Pending {
        verifier,
        deadline: Instant::now() + Duration::from_secs(300),
    });
    Ok(())
}

#[tauri::command]
async fn poll_login(state: State<'_, Desktop>) -> Reply<bool> {
    let mut pending = state.login.lock().await;
    let Some(login) = pending.as_ref() else {
        return Ok(false);
    };
    if login.deadline <= Instant::now() {
        *pending = None;
        return Err("登录请求已过期，请重新登录".into());
    }
    let result = state
        .request(
            Method::POST,
            "/api/desktop/login/exchange",
            Some(json!({"verifier": login.verifier})),
            false,
        )
        .await?;
    match result["status"].as_str() {
        Some("pending") => Ok(false),
        Some("approved") => {
            let token = result["token"].as_str().ok_or("登录响应缺少凭证")?;
            state.remember(None, Some(token));
            *pending = None;
            Ok(true)
        }
        _ => Err("无法识别登录状态".into()),
    }
}

#[tauri::command]
async fn cancel_login(state: State<'_, Desktop>) -> Reply<bool> {
    *state.login.lock().await = None;
    let signed_in = state.session.lock().expect("session lock").is_some();
    Ok(signed_in)
}

#[tauri::command]
async fn sign_out(state: State<'_, Desktop>) -> Reply<()> {
    let _op = state.operations.lock().await;
    // Signing out must work offline too. The server session then simply expires.
    let _ = state
        .request(Method::POST, "/api/desktop/sign-out", None, true)
        .await;
    state.remember(None, None);
    Ok(())
}

#[tauri::command]
async fn desktop_session(state: State<'_, Desktop>) -> Reply<Value> {
    state
        .request(Method::GET, "/api/desktop/session", None, true)
        .await
}

#[tauri::command]
async fn team_keys(state: State<'_, Desktop>, org_id: Uuid) -> Reply<Value> {
    let _op = state.operations.lock().await;
    state
        .request(
            Method::POST,
            "/api/desktop/orgs/active",
            Some(json!({"org_id": org_id})),
            true,
        )
        .await?;
    state
        .request(Method::GET, "/api/desktop/keys", None, true)
        .await
}

#[tauri::command]
async fn reveal_key(state: State<'_, Desktop>, key_id: Uuid, org_id: Uuid) -> Reply<String> {
    let _op = state.operations.lock().await;
    state
        .request(
            Method::POST,
            "/api/desktop/orgs/active",
            Some(json!({"org_id": org_id})),
            true,
        )
        .await?;
    let value = state
        .request(
            Method::GET,
            &format!("/api/desktop/keys/{key_id}/reveal"),
            None,
            true,
        )
        .await?;
    value["key"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| "无法读取 API Key".into())
}

#[derive(Deserialize)]
struct Catalog {
    data: Vec<Model>,
}

async fn eligible(state: &Desktop, tool: tools::Tool, key: &Value) -> Reply<Vec<Model>> {
    let response = state
        .request(Method::GET, "/v1/models", None, false)
        .await?;
    let catalog: Catalog =
        serde_json::from_value(response).map_err(|_| "无法读取模型目录".to_string())?;
    let permits = |id: &str, mode: &Value, list: &Value| {
        let listed = list
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item.as_str() == Some(id)));
        match mode.as_str() {
            Some("allow") => listed,
            Some("deny") => !listed,
            _ => true,
        }
    };
    let mut models: Vec<_> = catalog
        .data
        .into_iter()
        .filter(|m| {
            m.mode == "chat"
                && tool
                    .protocol
                    .is_some_and(|p| m.supported_protocols.iter().any(|s| s == p))
                && permits(&m.id, &key["model_mode"], &key["model_list"])
                && permits(&m.id, &key["team_model_mode"], &key["team_model_list"])
                && m.id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._/-:+".contains(&b))
                && (tool.id != "claude-desktop" || adapters::claude_desktop_model(&m.id))
        })
        .collect();
    order(tool.id, &mut models);
    Ok(models)
}

/// The first model becomes the default of tools that need one: the newest model of the
/// tool's own maker when dlazy carries that family, otherwise the newest one from OpenAI.
fn order(tool: &str, models: &mut [Model]) {
    let own = match tool {
        "grokbuild" => "x-ai/",
        "kimi" => "moonshotai/",
        "mcode" => "minimax/",
        "dsh" => "deepseek/",
        "zcode" => "z-ai/",
        _ => "openai/",
    };
    models.sort_by(|a, b| {
        let rank = |m: &Model| (!m.id.starts_with(own), !m.id.starts_with("openai/"));
        (rank(a), b.created, &a.id).cmp(&(rank(b), a.created, &b.id))
    });
}

async fn chosen_key(state: &Desktop, key_id: Uuid, org_id: Uuid) -> Reply<Value> {
    state
        .request(
            Method::POST,
            "/api/desktop/orgs/active",
            Some(json!({"org_id": org_id})),
            true,
        )
        .await?;
    let keys = state
        .request(Method::GET, "/api/desktop/keys", None, true)
        .await?;
    let mut key = keys["keys"]
        .as_array()
        .and_then(|rows| {
            rows.iter().find(|row| {
                row["id"].as_str().and_then(|s| Uuid::parse_str(s).ok()) == Some(key_id)
                    && row["enabled"] == true
                    && row["expired"] != true
                    && row["is_mine"] == true
            })
        })
        .cloned()
        .ok_or("请选择该团队内由你创建、已启用且未过期的 API Key")?;
    key["team_model_mode"] = keys["team_model_mode"].clone();
    key["team_model_list"] = keys["team_model_list"].clone();
    Ok(key)
}

#[tauri::command]
async fn tool_models(
    state: State<'_, Desktop>,
    tool_id: String,
    key_id: Uuid,
    org_id: Uuid,
) -> Reply<Vec<Model>> {
    let _op = state.operations.lock().await;
    let tool = tools::find(&tool_id).map_err(message)?;
    let key = chosen_key(&state, key_id, org_id).await?;
    eligible(&state, tool, &key).await
}

#[tauri::command]
async fn apply_tool(
    state: State<'_, Desktop>,
    tool_id: String,
    key_id: Uuid,
    org_id: Uuid,
    model: Option<String>,
    replace: bool,
) -> Reply<()> {
    let _op = state.operations.lock().await;
    let tool = tools::find(&tool_id).map_err(message)?;
    let journal = journal(&state.dir, tool);
    let _file_lock = lock_config(&state.dir).map_err(message)?;
    let previous = files::Backup::load(&journal).map_err(message)?;
    if previous.is_some() && !replace {
        return Err("请先恢复当前配置，再应用新的 API Key".into());
    }
    if tools::locate(tool, &state.home, &tools::search_path(&state.home)).is_none() {
        return Err("请先安装该工具并重新检测".into());
    }
    let key = chosen_key(&state, key_id, org_id).await?;
    let team = state
        .request(Method::GET, "/api/desktop/session", None, true)
        .await?;
    if team["org"]["id"]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        != Some(org_id)
    {
        return Err("当前团队已变更，请刷新后重试".into());
    }
    let needs_models =
        tool.catalog || model.is_some() || matches!(tool.id, "claude-desktop" | "hermes");
    let models = if needs_models {
        eligible(&state, tool, &key).await?
    } else {
        Vec::new()
    };
    if model
        .as_ref()
        .is_some_and(|id| tool.select_in_tool || !models.iter().any(|m| &m.id == id))
    {
        return Err("该工具或 API Key 无法使用所选模型".into());
    }
    let secret = state
        .request(
            Method::GET,
            &format!("/api/desktop/keys/{key_id}/reveal"),
            None,
            true,
        )
        .await?;
    let secret = secret["key"]
        .as_str()
        .filter(|key| {
            key.starts_with("sk-dl-") && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        .ok_or("API Key 格式不正确")?;
    let write = || {
        let changes = Plan {
            tool,
            home: &state.home,
            app: &state.dir,
            base: &state.base,
            key: secret,
            models: &models,
            forced: model.as_deref(),
        }
        .changes()?;
        files::Backup::apply(
            &journal,
            key["name"].as_str().unwrap_or("API Key").into(),
            team["org"]["name"].as_str().unwrap_or("团队").into(),
            model.clone(),
            changes,
        )
    };
    // Changing the key starts again from the user's own settings, so that restoring later
    // still returns to them. Edits made since the last apply are never silently discarded,
    // and a key that cannot be written leaves the earlier one in place.
    match &previous {
        Some(previous) => previous.replace(&journal, write),
        None => write(),
    }
    .map_err(message)
}

fn lock_config(dir: &std::path::Path) -> Result<std::fs::File> {
    std::fs::create_dir_all(dir)?;
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("config.lock"))?;
    lock.try_lock()
        .context("另一项工具配置操作正在进行，请稍后重试")?;
    Ok(lock)
}

#[tauri::command]
async fn restore_tool(state: State<'_, Desktop>, tool_id: String, force: bool) -> Reply<()> {
    let _op = state.operations.lock().await;
    let _file_lock = lock_config(&state.dir).map_err(message)?;
    let path = journal(&state.dir, tools::find(&tool_id).map_err(message)?);
    let Some(backup) = files::Backup::load(&path).map_err(message)? else {
        return Ok(());
    };
    backup.restore(&path, force).map_err(message)
}

#[derive(Serialize)]
struct Applied {
    key_name: String,
    team_name: String,
    model: Option<String>,
    conflict: bool,
}
#[derive(Serialize)]
struct ToolStatus {
    #[serde(flatten)]
    tool: tools::Tool,
    desktop: bool,
    installed: bool,
    applied: Option<Applied>,
    config_error: Option<String>,
}

#[tauri::command]
async fn list_tools(state: State<'_, Desktop>) -> Reply<Vec<ToolStatus>> {
    let (home, dir) = (state.home.clone(), state.dir.clone());
    // Looking through the disk and asking the login shell for its PATH must not freeze the window.
    tauri::async_runtime::spawn_blocking(move || {
        let paths = tools::search_path(&home);
        tools::TOOLS
            .iter()
            .copied()
            .map(|tool| {
                let info = files::Backup::load(&journal(&dir, tool)).and_then(|backup| {
                    backup
                        .map(|b| {
                            let conflict = b.conflict()?;
                            Ok(Applied {
                                key_name: b.key_name,
                                team_name: b.team_name,
                                model: b.model,
                                conflict,
                            })
                        })
                        .transpose()
                });
                let (applied, config_error) = match info {
                    Ok(applied) => (applied, None),
                    Err(e) => (None, Some(message(e))),
                };
                let program = tools::locate(tool, &home, &paths);
                ToolStatus {
                    tool,
                    desktop: match program {
                        Some(tools::Program::App(_)) => true,
                        Some(tools::Program::Cli(_)) => false,
                        None => tool.binary.is_none(),
                    },
                    installed: program.is_some(),
                    applied,
                    config_error,
                }
            })
            .collect()
    })
    .await
    .map_err(|_| "无法检测本机工具".to_string())
}

#[tauri::command]
fn launch_tool(state: State<'_, Desktop>, tool_id: String) -> Reply<()> {
    let tool = tools::find(&tool_id).map_err(message)?;
    let config = state.dir.join("agy.env");
    let use_config = tool.id == "agy" && config.is_file();
    tools::launch(
        tool,
        &state.home,
        &state.dir,
        use_config.then_some(config.as_path()),
    )
    .map_err(message)
}

#[tauri::command]
fn open_page(state: State<'_, Desktop>, page: String) -> Reply<()> {
    let url = match page.as_str() {
        "manage" => format!("{}/manage/api-keys", state.base),
        "home" => state.base.clone(),
        _ => tools::find(&page).map_err(message)?.url.into(),
    };
    open::that_detached(url).map_err(|_| "无法打开系统浏览器".into())
}

/// The caller's own requests over the last day and the team balance, for the tray panel.
#[tauri::command]
async fn activity(state: State<'_, Desktop>) -> Reply<Value> {
    state
        .request(Method::GET, "/api/desktop/summary", None, true)
        .await
}

#[tauri::command]
fn show_main(app: AppHandle) {
    tray::show_main(&app);
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

fn main() {
    tauri::Builder::default()
        // Starting dlazy again brings back the window of the copy that is already running.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            tray::show_main(app)
        }))
        .setup(|app| {
            app.manage(Desktop::new(app.path().app_local_data_dir()?)?);
            tray::setup(app)?;
            Ok(())
        })
        // Closing a window keeps dlazy in the tray. Quitting is in the tray menu and panel.
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            start_login,
            poll_login,
            cancel_login,
            sign_out,
            desktop_session,
            team_keys,
            reveal_key,
            tool_models,
            apply_tool,
            restore_tool,
            list_tools,
            launch_tool,
            open_page,
            activity,
            show_main,
            quit
        ])
        .build(tauri::generate_context!())
        .expect("无法启动 dlazy")
        .run(|app, event| {
            // A click on the Dock icon while every window is hidden.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                tray::show_main(app);
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_defaults_to_the_newest_model_of_its_own_maker() {
        let model = |id: &str, created| Model {
            id: id.into(),
            name: None,
            mode: "chat".into(),
            supported_protocols: Vec::new(),
            context_window: None,
            max_output_tokens: None,
            created: Some(created),
        };
        let mut models = vec![
            model("anthropic/claude", 9),
            model("openai/gpt-old", 1),
            model("moonshotai/kimi-old", 2),
            model("openai/gpt-new", 5),
            model("moonshotai/kimi-new", 4),
        ];
        let ids = |models: &[Model]| models.iter().map(|m| m.id.clone()).collect::<Vec<_>>();
        order("kimi", &mut models);
        assert_eq!(
            ids(&models),
            [
                "moonshotai/kimi-new",
                "moonshotai/kimi-old",
                "openai/gpt-new",
                "openai/gpt-old",
                "anthropic/claude"
            ]
        );
        order("codex", &mut models);
        assert_eq!(ids(&models)[..2], ["openai/gpt-new", "openai/gpt-old"]);
    }
}
