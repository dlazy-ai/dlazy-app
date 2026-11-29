//! The tray icon that stays after the window is closed, and the small panel shown while
//! the pointer rests on it.
use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    App, AppHandle, Manager, PhysicalPosition, PhysicalSize, Rect, WebviewUrl,
    WebviewWindowBuilder,
};

const PANEL: &str = "panel";
const WIDTH: f64 = 320.0;
const HEIGHT: f64 = 328.0;
/// Space between the icon and the panel, in logical pixels.
const GAP: f64 = 6.0;

/// One watcher at a time decides when the pointer has left.
static WATCHING: AtomicBool = AtomicBool::new(false);

type Area = (PhysicalPosition<f64>, PhysicalSize<f64>);

fn contains((at, size): Area, point: PhysicalPosition<f64>, margin: f64) -> bool {
    point.x >= at.x - margin
        && point.x <= at.x + size.width + margin
        && point.y >= at.y - margin
        && point.y <= at.y + size.height + margin
}

pub fn show_main(app: &AppHandle) {
    if let Some(panel) = app.get_webview_window(PANEL) {
        let _ = panel.hide();
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// The tray menu, kept so that it can follow the language of the pages.
struct Labels {
    open: MenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
}

fn labels(locale: &str) -> (&'static str, &'static str) {
    match locale {
        "zh" => ("打开 dlazy", "退出"),
        "zh-TW" => ("開啟 dlazy", "結束"),
        "ja" => ("dlazy を開く", "終了"),
        "ko" => ("dlazy 열기", "종료"),
        "ru" => ("Открыть dlazy", "Выйти"),
        "es" => ("Abrir dlazy", "Salir"),
        "fr" => ("Ouvrir dlazy", "Quitter"),
        "de" => ("dlazy öffnen", "Beenden"),
        "pt" => ("Abrir dlazy", "Sair"),
        _ => ("Open dlazy", "Quit"),
    }
}

pub fn set_language(app: &AppHandle, locale: &str) {
    let Some(menu) = app.try_state::<Labels>() else {
        return;
    };
    let (open, quit) = labels(locale);
    let _ = menu.open.set_text(open);
    let _ = menu.quit.set_text(quit);
}

pub fn setup(app: &App, locale: &str) -> tauri::Result<()> {
    let panel = WebviewWindowBuilder::new(app, PANEL, WebviewUrl::App("index.html#panel".into()))
        .title("dlazy")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .accept_first_mouse(true)
        .focused(false)
        .visible(false);
    // Resting the pointer on the tray must not take the keyboard away from the app in use.
    #[cfg(windows)]
    let panel = panel.focusable(false);
    panel.build()?;

    let (open, quit) = labels(locale);
    let open = MenuItem::with_id(app, "open", open, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", quit, true, None::<&str>)?;
    let mut tray = TrayIconBuilder::with_id("dlazy")
        // Linux reports neither clicks nor the pointer, so the menu offers both actions as well.
        .menu(&Menu::with_items(app, &[&open, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } => show_main(tray.app_handle()),
            TrayIconEvent::Enter { position, rect, .. } => {
                show_panel(tray.app_handle(), position, rect)
            }
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    app.manage(Labels { open, quit });
    Ok(())
}

fn show_panel(app: &AppHandle, pointer: PhysicalPosition<f64>, icon: Rect) {
    let Some(panel) = app.get_webview_window(PANEL) else {
        return;
    };
    // The tray reports in its own coordinates. Line them up with the ones windows use.
    let Ok(cursor) = app.cursor_position() else {
        return;
    };
    let at = icon.position.to_physical::<f64>(1.0);
    let size = icon.size.to_physical::<f64>(1.0);
    let at = PhysicalPosition::new(at.x + cursor.x - pointer.x, at.y + cursor.y - pointer.y);
    let monitor = app
        .monitor_from_point(cursor.x, cursor.y)
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else {
        return;
    };
    let scale = monitor.scale_factor();
    let (width, height, gap) = (WIDTH * scale, HEIGHT * scale, GAP * scale);
    let left = monitor.position().x as f64 + gap;
    let right = monitor.position().x as f64 + monitor.size().width as f64 - width - gap;
    let top = monitor.position().y as f64;
    let bottom = top + monitor.size().height as f64;
    let x = (at.x + size.width / 2.0 - width / 2.0).min(right).max(left);
    // Under a menu bar icon, above a taskbar icon.
    let below = at.y + size.height + gap;
    let y = if below + height <= bottom {
        below
    } else {
        (at.y - height - gap).max(top)
    };
    let _ = panel.set_position(PhysicalPosition::new(x, y));
    let _ = panel.show();
    // The page keeps its last figures while hidden, and refreshes them each time it appears.
    let _ = panel.eval("window.dispatchEvent(new Event('dlazy:show'))");

    if WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    thread::spawn(move || {
        let mut away = 0;
        // Two misses in a row, so crossing the gap between icon and panel does not close it.
        while away < 2 {
            thread::sleep(Duration::from_millis(150));
            let (Ok(cursor), Ok(origin), Ok(extent)) = (
                app.cursor_position(),
                panel.outer_position(),
                panel.outer_size(),
            ) else {
                break;
            };
            let window = (
                PhysicalPosition::new(origin.x as f64, origin.y as f64),
                PhysicalSize::new(extent.width as f64, extent.height as f64),
            );
            let inside = contains(window, cursor, gap + 2.0) || contains((at, size), cursor, 2.0);
            away = if inside { 0 } else { away + 1 };
            if !panel.is_visible().unwrap_or(false) {
                break;
            }
        }
        let _ = panel.hide();
        WATCHING.store(false, Ordering::SeqCst);
    });
}
