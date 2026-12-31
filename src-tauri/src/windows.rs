//! Main window, tray popover and the tray icon itself.

use crate::model::Totals;
use crate::tray_icon::{self, Beacon};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, Rect, Runtime, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

pub const MAIN: &str = "main";
pub const POPOVER: &str = "popover";
const TRAY: &str = "lemnos";
const POPOVER_WIDTH: f64 = 380.0;
/// Gap between popover and tray icon when it drops down (macOS menu bar).
const GAP_DOWN: f64 = 8.0;
/// Gap above the taskbar and from screen edges when it rises up (Windows).
const GAP_UP: f64 = 12.0;

#[derive(Default)]
pub struct PopoverState {
    /// Tray icon rect from the last click, in physical pixels: x, y, w, h.
    anchor: Mutex<Option<(f64, f64, f64, f64)>>,
    /// When focus loss last hid the popover. A tray click right after is the same click.
    hidden_at: Mutex<Option<Instant>>,
    /// Last icon drawn, to skip redundant updates.
    icon: Mutex<Option<(Beacon, usize, bool)>>,
}

/// Where the main window opens.
pub enum Open<'a> {
    Home,
    Screen(&'a str),
    Session(&'a str),
}

/// Same web view settings for every window (WebView2 requires one set per process). The GPU
/// process is turned off: it held about 90 MB at idle, and these flat screens draw fine without.
/// Background networking is turned off too: the web view only loads the app's own files, so it
/// has no reason to reach the internet on its own (updates, reporting, hint lists).
fn webview<'a>(app: &'a AppHandle, label: &str) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let b = WebviewWindowBuilder::new(app, label, WebviewUrl::default());
    #[cfg(windows)]
    let b = b.additional_browser_args(concat!(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,",
        "OptimizationHints,AutofillServerCommunication,MediaRouter,Translate ",
        "--disable-gpu --disable-background-networking --disable-component-update ",
        "--disable-domain-reliability --disable-sync --no-pings --disable-breakpad",
    ));
    b
}

/// The main window exists only while open: closing it frees its web view (about 35 MB);
/// opening builds it again, starting on `at`.
fn build_main(app: &AppHandle, at: &Open) -> tauri::Result<()> {
    let launch = match at {
        Open::Home => serde_json::json!({}),
        Open::Screen(s) => serde_json::json!({ "screen": s }),
        Open::Session(id) => serde_json::json!({ "session": id }),
    };
    let builder = webview(app, MAIN)
        .title("Lemnos")
        .inner_size(960.0, 640.0)
        .min_inner_size(820.0, 560.0)
        .initialization_script(format!("window.__LEMNOS_OPEN__ = {launch};"));
    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true);
    #[cfg(not(target_os = "macos"))]
    let builder = builder.decorations(false);
    let main = builder.build()?;
    let _ = main.set_focus();
    Ok(())
}

pub fn create(app: &AppHandle, hidden: bool) -> tauri::Result<()> {
    app.manage(PopoverState::default());
    if !hidden {
        build_main(app, &Open::Home)?;
    }

    let popover = webview(app, POPOVER)
        .title("Lemnos")
        .inner_size(POPOVER_WIDTH, 420.0)
        .decorations(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .build()?;
    let handle = popover.clone();
    popover.on_window_event(move |e| {
        if let WindowEvent::Focused(false) = e {
            let _ = handle.hide();
            *lock(&handle.state::<PopoverState>().hidden_at) = Some(Instant::now());
        }
    });

    let open = MenuItem::with_id(app, "open", "Open Lemnos", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let pause = CheckMenuItem::with_id(app, "pause", "Pause alerts", true, false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &settings,
            &pause,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    app.manage(PauseItem(pause));
    let idle = icon_image(Beacon::Idle, 0, dark_taskbar(app));
    #[cfg(target_os = "macos")]
    let builder = TrayIconBuilder::with_id(TRAY).icon_templated(idle);
    #[cfg(not(target_os = "macos"))]
    let builder = TrayIconBuilder::with_id(TRAY).icon(idle);
    builder
        .tooltip("Lemnos")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "open" => show_main(app),
            "settings" => show_main_at(app, Open::Screen("settings")),
            "pause" => crate::ipc::toggle_pause(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = e
            {
                toggle_popover(tray.app_handle(), Some(rect));
            }
        })
        .build(app)?;
    Ok(())
}

struct PauseItem(CheckMenuItem<tauri::Wry>);

/// Keeps the tray's "Pause alerts" tick in step with settings.
pub fn set_pause_checked(app: &AppHandle, paused: bool) {
    if let Some(item) = app.try_state::<PauseItem>() {
        let _ = item.0.set_checked(paused);
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn show_main(app: &AppHandle) {
    show_main_at(app, Open::Home);
}

/// Brings the main window forward on `at`, building it if it was closed.
pub fn show_main_at(app: &AppHandle, at: Open) {
    if let Some(w) = app.get_webview_window(POPOVER) {
        let _ = w.hide();
    }
    let Some(w) = app.get_webview_window(MAIN) else {
        let _ = build_main(app, &at);
        return;
    };
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_focus();
    let _ = match at {
        Open::Home => Ok(()),
        Open::Screen(s) => tauri::Emitter::emit_to(app, MAIN, "navigate", s),
        Open::Session(id) => tauri::Emitter::emit_to(app, MAIN, "open-session", id),
    };
}

/// Shows the popover next to the tray icon, or hides it if it is open.
/// `rect` is the clicked icon; `None` (global shortcut) reuses the last one.
pub fn toggle_popover<R: Runtime>(app: &AppHandle<R>, rect: Option<Rect>) {
    let Some(w) = app.get_webview_window(POPOVER) else {
        return;
    };
    let state = app.state::<PopoverState>();
    if w.is_visible().unwrap_or(false) {
        let _ = w.hide();
        return;
    }
    if lock(&state.hidden_at).is_some_and(|t| t.elapsed() < Duration::from_millis(300)) {
        return; // this click is what took focus away and closed it
    }
    if let Some(r) = rect {
        let scale = w.scale_factor().unwrap_or(1.0);
        let p = r.position.to_physical::<f64>(scale);
        let s = r.size.to_physical::<f64>(scale);
        *lock(&state.anchor) = Some((p.x, p.y, s.width, s.height));
    }
    position_popover(&w);
    let _ = w.show();
    let _ = w.set_focus();
}

fn position_popover<R: Runtime>(w: &WebviewWindow<R>) {
    let anchor = *lock(&w.state::<PopoverState>().anchor);
    let monitor = match anchor {
        Some((x, y, _, _)) => w.monitor_from_point(x, y).ok().flatten(),
        None => None,
    }
    .or_else(|| w.primary_monitor().ok().flatten());
    let (Some(monitor), Ok(size)) = (monitor, w.outer_size()) else {
        return;
    };
    let scale = monitor.scale_factor();
    let wa = monitor.work_area();
    let work = (
        wa.position.x as f64,
        wa.position.y as f64,
        wa.size.width as f64,
        wa.size.height as f64,
    );
    // No click yet: pretend the icon sits in the usual corner for this OS.
    let anchor = anchor.unwrap_or(if cfg!(target_os = "macos") {
        (work.0 + work.2, work.1, 0.0, 0.0)
    } else {
        (work.0 + work.2, work.1 + work.3, 0.0, 0.0)
    });
    let (x, y) = place(anchor, work, (size.width as f64, size.height as f64), scale);
    let _ = w.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
}

/// Top-left corner for a popover of `size` next to `anchor`, inside `work` (all physical px).
/// Below the icon if it sits in the top half of the screen, otherwise above it.
pub fn place(
    anchor: (f64, f64, f64, f64),
    work: (f64, f64, f64, f64),
    size: (f64, f64),
    scale: f64,
) -> (f64, f64) {
    let (ax, ay, aw, ah) = anchor;
    let (wx, wy, ww, wh) = work;
    let (w, h) = size;
    let (edge, down) = (GAP_UP * scale, GAP_DOWN * scale);
    let x = (ax + aw / 2.0 - w / 2.0)
        .min(wx + ww - w - edge)
        .max(wx + edge);
    let y = if ay + ah / 2.0 < wy + wh / 2.0 {
        (ay + ah).max(wy) + down
    } else {
        ay.min(wy + wh) - h - edge
    };
    (x, y.max(wy).min(wy + wh - h))
}

/// The popover's content height changed: resize and keep it anchored.
#[tauri::command]
pub fn fit_popover(window: WebviewWindow, height: f64) {
    if window.label() != POPOVER {
        return;
    }
    let _ = window.set_size(LogicalSize::new(POPOVER_WIDTH, height.clamp(120.0, 640.0)));
    position_popover(&window);
}

// Async: building a window inside a synchronous command can deadlock on Windows.
#[tauri::command]
pub async fn open_main(app: AppHandle) {
    show_main(&app);
}

/// Opens the main window on one session (from the popover).
#[tauri::command]
pub async fn open_session(app: AppHandle, id: String) {
    show_main_at(&app, Open::Session(&id));
}

fn dark_taskbar<R: Runtime>(app: &AppHandle<R>) -> bool {
    // shortcut: uses the app theme (AppsUseLightTheme), not the taskbar's own setting
    // (SystemUsesLightTheme); they differ only in mixed modes. Read the registry if users report it.
    app.get_webview_window(MAIN)
        .and_then(|w| w.theme().ok())
        .is_some_and(|t| t == tauri::Theme::Dark)
}

fn icon_image(state: Beacon, waiting: usize, dark: bool) -> Image<'static> {
    let mac = cfg!(target_os = "macos");
    let badge = if mac {
        None
    } else {
        tray_icon::badge_label(waiting)
    };
    let rgb = if dark && !mac { [255; 3] } else { [0; 3] };
    let size = tray_icon::SIZE as u32;
    Image::new_owned(tray_icon::render(state, badge.as_deref(), rgb), size, size)
}

/// Redraws the tray icon, badge and tooltip when the counts or theme change.
pub fn update_tray<R: Runtime>(app: &AppHandle<R>, totals: &Totals) {
    let state = match (totals.waiting, totals.running) {
        (w, _) if w > 0 => Beacon::Waiting,
        (_, r) if r > 0 => Beacon::Running,
        _ => Beacon::Idle,
    };
    let key = (state, totals.waiting, dark_taskbar(app));
    let ps = app.state::<PopoverState>();
    let mut last = lock(&ps.icon);
    if *last == Some(key) {
        return;
    }
    *last = Some(key);
    let Some(tray) = app.tray_by_id(TRAY) else {
        return;
    };
    let tooltip = match (totals.waiting, totals.running) {
        (0, 0) => "Lemnos".to_owned(),
        (0, r) => format!("Lemnos — {r} running"),
        (w, _) => format!("Lemnos — {w} waiting"),
    };
    let image = icon_image(key.0, key.1, key.2);
    let _ = if cfg!(target_os = "macos") {
        tray.set_icon_templated(Some(image))
    } else {
        tray.set_icon(Some(image))
    };
    let _ = tray.set_tooltip(Some(tooltip));
    #[cfg(target_os = "macos")]
    let _ = tray.set_title(tray_icon::badge_label(totals.waiting));
}

#[cfg(test)]
mod tests {
    use super::place;

    const WORK: (f64, f64, f64, f64) = (0.0, 0.0, 1920.0, 1032.0); // 48px taskbar at the bottom

    #[test]
    fn rises_above_a_bottom_taskbar_and_stays_12px_from_the_edge() {
        let (x, y) = place((1800.0, 1040.0, 24.0, 32.0), WORK, (380.0, 400.0), 1.0);
        assert_eq!(x, 1920.0 - 380.0 - 12.0);
        assert_eq!(y, 1032.0 - 400.0 - 12.0);
    }

    #[test]
    fn drops_below_a_menu_bar_icon_centred_on_it() {
        let menu_bar_work = (0.0, 25.0, 1440.0, 875.0);
        let (x, y) = place(
            (1000.0, 0.0, 22.0, 24.0),
            menu_bar_work,
            (380.0, 400.0),
            1.0,
        );
        assert_eq!(x, 1011.0 - 190.0);
        assert_eq!(y, 25.0 + 8.0);
    }

    #[test]
    fn scales_gaps_on_hidpi() {
        let (x, _) = place(
            (3800.0, 2100.0, 48.0, 48.0),
            (0.0, 0.0, 3840.0, 2064.0),
            (760.0, 800.0),
            2.0,
        );
        assert_eq!(x, 3840.0 - 760.0 - 24.0);
    }
}
