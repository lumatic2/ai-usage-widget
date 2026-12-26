//! The widget's window, its tray icon and menu, and the settings window.

use crate::{AppState, PublicSettings};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::window::Color;
use tauri::{
    AppHandle, LogicalUnit, Manager, Monitor, PhysicalPosition, PhysicalSize, Theme, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowSizeConstraints, Wry,
};
use tauri_plugin_notification::NotificationExt;

/// For one, two and three panels at the medium text size, in logical pixels.
const WIDTHS: [f64; 3] = [410.0, 780.0, 1150.0];
/// Narrower bars have no room for their numbers.
const MIN_WIDTHS: [f64; 3] = [370.0, 690.0, 1010.0];
/// Until the page asks for the height it needs.
const FIRST_HEIGHT: u32 = 320;
const FIRST_POSITION: PhysicalPosition<i32> = PhysicalPosition { x: 40, y: 40 };
/// Between the widget and the settings window.
const GAP: i32 = 12;
const TRAY: &str = "widget";

/// Part of the screen, in physical pixels.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Rect {
    fn new(position: PhysicalPosition<i32>, size: PhysicalSize<u32>) -> Rect {
        Rect {
            left: position.x,
            top: position.y,
            right: position.x + size.width as i32,
            bottom: position.y + size.height as i32,
        }
    }
}

/// A monitor. Its name stays when the monitors are arranged differently, for example
/// because one of them is off.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Screen {
    name: String,
    area: Rect,
    scale: f64,
}

impl Screen {
    fn new(monitor: &Monitor) -> Option<Screen> {
        Some(Screen {
            name: monitor.name()?.clone(),
            area: Rect::new(*monitor.position(), *monitor.size()),
            scale: monitor.scale_factor(),
        })
    }
}

fn screens(win: &WebviewWindow) -> Vec<Screen> {
    let monitors = win.available_monitors().unwrap_or_default();
    monitors.iter().filter_map(Screen::new).collect()
}

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}

fn width_index(settings: &PublicSettings) -> usize {
    let panels = [settings.show_claude, settings.show_codex, settings.show_gemini];
    panels.iter().filter(|is_shown| **is_shown).count().clamp(1, WIDTHS.len()) - 1
}

/// In physical pixels. Without a `width` the panels get their default one.
fn set_size(
    win: &WebviewWindow,
    settings: &PublicSettings,
    width: Option<u32>,
    height: u32,
) -> tauri::Result<()> {
    let scale = win.scale_factor()?;
    let [default, min] = [WIDTHS, MIN_WIDTHS]
        .map(|widths| widths[width_index(settings)] * f64::from(settings.ui_scale));
    let physical = |width: f64| (width * scale).round() as u32;
    // For the edges that the user drags. Only the page knows how much it has to
    // show, so the height is not up to them.
    let fixed = Some(LogicalUnit(f64::from(height) / scale).into());
    win.set_size_constraints(WindowSizeConstraints {
        min_width: Some(LogicalUnit(min).into()),
        max_width: None,
        min_height: fixed,
        max_height: fixed,
    })?;
    let width = width.unwrap_or(physical(default)).max(physical(min));
    win.set_size(PhysicalSize { width, height })
}

/// Note where the widget is and how large, for its next start.
pub fn remember(app: &AppHandle, settings: &mut PublicSettings) -> tauri::Result<()> {
    let Some(win) = main_window(app) else { return Ok(()) };
    let (position, size) = (win.outer_position()?, win.inner_size()?);
    // Windows parks minimized windows at -32000.
    if position.x > -32000 && size.width > 0 && size.height > 0 {
        (settings.x, settings.y) = (position.x, position.y);
        (settings.width, settings.height) = (Some(size.width), Some(size.height));
        settings.screen = win.current_monitor()?.as_ref().and_then(Screen::new);
    }
    Ok(())
}

/// Put the widget where it was, as large as it was.
pub fn restore(app: &AppHandle, settings: &mut PublicSettings) {
    let Some(win) = main_window(app) else { return };
    let _ = win.set_position(remembered_position(settings, &screens(&win)));
    let rescale = match (&settings.screen, win.scale_factor()) {
        (Some(old), Ok(scale)) => scale / old.scale,
        _ => 1.0,
    };
    let size = |physical: u32| (f64::from(physical) * rescale).round() as u32;
    let height = settings.height.map_or(FIRST_HEIGHT, size);
    let _ = set_size(&win, settings, settings.width.map(size), height);
    let _ = remember(app, settings);
    let _ = win.set_always_on_top(settings.always_on_top);
    // It opens without taking the keyboard from other programs. Only the question of
    // the first start needs it.
    if !settings.consent_accepted {
        let _ = win.set_focus();
    }
}

/// The same place on the screen that the widget was on, wherever that screen is now. If
/// nobody could see the widget there, it starts over.
fn remembered_position(settings: &PublicSettings, screens: &[Screen]) -> PhysicalPosition<i32> {
    let (mut x, mut y) = (settings.x, settings.y);
    if let Some(old) = &settings.screen {
        if let Some(now) = screens.iter().find(|screen| screen.name == old.name) {
            x += now.area.left - old.area.left;
            y += now.area.top - old.area.top;
        }
    }
    // Enough of the title area must be reachable to drag the widget.
    let is_reachable = screens.iter().any(|Screen { area, .. }| {
        (area.left..area.right).contains(&(x + 100)) && (area.top..area.bottom).contains(&(y + 40))
    });
    if is_reachable || screens.is_empty() {
        PhysicalPosition { x, y }
    } else {
        FIRST_POSITION
    }
}

/// Fit the width to the number of panels and the text size. Otherwise the widget
/// keeps the width it was given by hand.
pub fn fit_width(app: &AppHandle, previous: &PublicSettings, next: &PublicSettings) {
    let is_same_width = width_index(previous) == width_index(next);
    if is_same_width && previous.ui_scale == next.ui_scale {
        return;
    }
    let Some(win) = main_window(app) else { return };
    let Ok(size) = win.inner_size() else { return };
    let scaled = (size.width as f32 * next.ui_scale / previous.ui_scale).round() as u32;
    let _ = set_size(&win, next, is_same_width.then_some(scaled), size.height);
}

/// The page needs another height.
#[tauri::command]
pub async fn fit_height(window: WebviewWindow, height: u32) -> Result<(), String> {
    let fitted = match window.label() {
        "main" => fit_widget(&window, height),
        _ => fit_settings(&window, height),
    };
    fitted.map_err(|e| e.to_string())
}

fn fit_widget(win: &WebviewWindow, height: u32) -> tauri::Result<()> {
    let (size, position) = (win.inner_size()?, win.outer_position()?);
    if size.height == height {
        return Ok(());
    }
    let settings = crate::settings(win.app_handle());
    let resize = || set_size(win, &settings, Some(size.width), height);
    let top = match win.current_monitor()? {
        Some(monitor) => {
            let screen = Rect::new(*monitor.position(), *monitor.size());
            top_after(Rect::new(position, size), height as i32, screen)
        }
        None => position.y,
    };
    if top == position.y {
        return resize();
    }
    let shift = || win.set_position(PhysicalPosition { x: position.x, y: top });
    if height > size.height {
        shift().and_then(|()| resize())
    } else {
        resize().and_then(|()| shift())
    }
}

/// Where the widget's top belongs once it has another height: in the lower half
/// of the screen its bottom edge stays where it is, so that it doesn't grow out
/// of the screen.
fn top_after(widget: Rect, height: i32, screen: Rect) -> i32 {
    let is_low = widget.top + widget.bottom > screen.top + screen.bottom;
    if is_low {
        (widget.bottom - height).max(screen.top)
    } else {
        widget.top
    }
}

/// Also shows the settings window, once its page is ready.
fn fit_settings(win: &WebviewWindow, height: u32) -> tauri::Result<()> {
    let widget = main_window(win.app_handle());
    let near = widget.as_ref().unwrap_or(win);
    let Some(monitor) = near.current_monitor()? else { return win.show() };
    let area = monitor.work_area();
    let area = Rect::new(area.position, area.size);
    let (inner, outer) = (win.inner_size()?, win.outer_size()?);
    let frame = outer.height.saturating_sub(inner.height);
    let height = height.min((area.bottom - area.top) as u32 - frame);
    win.set_size(PhysicalSize { width: inner.width, height })?;
    if win.is_visible()? {
        return Ok(());
    }
    if let Some(widget) = widget {
        let widget = Rect::new(widget.outer_position()?, widget.outer_size()?);
        let size = PhysicalSize { width: outer.width, height: height + frame };
        win.set_position(beside(widget, size, area))?;
    }
    win.show()?;
    win.set_focus()
}

/// Next to the widget, so that its changes can be watched; if there is no room,
/// in the middle of the screen.
fn beside(widget: Rect, size: PhysicalSize<u32>, area: Rect) -> PhysicalPosition<i32> {
    let (width, height) = (size.width as i32, size.height as i32);
    let (max_x, max_y) = (area.right - width, area.bottom - height);
    let x = widget.left.clamp(area.left, max_x.max(area.left));
    let y = widget.top.clamp(area.top, max_y.max(area.top));
    if widget.right + GAP <= max_x {
        PhysicalPosition { x: widget.right + GAP, y }
    } else if widget.left - GAP - width >= area.left {
        PhysicalPosition { x: widget.left - GAP - width, y }
    } else if widget.bottom + GAP <= max_y {
        PhysicalPosition { x, y: widget.bottom + GAP }
    } else if widget.top - GAP - height >= area.top {
        PhysicalPosition { x, y: widget.top - GAP - height }
    } else {
        PhysicalPosition { x: (area.left + max_x) / 2, y: (area.top + max_y) / 2 }
    }
}

/// Not on the main thread: building a window there blocks for good.
#[tauri::command]
pub async fn open_settings(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("settings") {
        return win.set_focus().map_err(|e| e.to_string());
    }
    let is_on_top = crate::settings(&app).always_on_top;
    let win = WebviewWindowBuilder::new(&app, "settings", WebviewUrl::App("settings.html".into()))
        .title(settings_title(&app))
        .inner_size(400.0, 600.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(is_on_top)
        .theme(Some(Theme::Dark))
        .background_color(Color(20, 23, 31, 255))
        // Until `fit_settings`.
        .visible(false)
        .build()
        .map_err(|e| e.to_string())?;
    // Its page measures itself with the scale of the screen it is on.
    if let Some(position) = main_window(&app).and_then(|widget| widget.outer_position().ok()) {
        let _ = win.set_position(position);
    }
    Ok(())
}

/// Applies to both windows, so that the widget doesn't cover its settings.
pub fn set_always_on_top(app: &AppHandle, is_on_top: bool) {
    for win in app.webview_windows().values() {
        let _ = win.set_always_on_top(is_on_top);
    }
}

pub fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    // The second half of a double click must not undo the first.
    static SKIP_NEXT: AtomicBool = AtomicBool::new(false);

    app.on_menu_event(|app, event| run_menu_item(app, event.id().as_ref()));
    let mut tray = TrayIconBuilder::with_id(TRAY)
        .tooltip(&app.package_info().name)
        .menu(&menu(app)?)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => {
                SKIP_NEXT.store(true, Ordering::Relaxed);
            }
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } if !SKIP_NEXT.swap(false, Ordering::Relaxed) => {
                let app = tray.app_handle();
                // Otherwise it may just be covered by another window.
                if is_visible(app) && crate::settings(app).always_on_top {
                    hide(app);
                } else {
                    show(app);
                }
            }
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app).map(|_| ())
}

/// Windows leaves the icon of a program that ends by itself in the taskbar until the mouse
/// gets there.
pub fn show_tray_icon(app: &AppHandle, show: bool) {
    if let Some(tray) = app.tray_by_id(TRAY) {
        let _ = tray.set_visible(show);
    }
}

/// For the tray icon and a right click on the widget. Its words depend on the
/// language and on whether the widget is visible.
fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let visibility = if is_visible(app) {
        crate::text(app, "Hide widget", "위젯 숨기기")
    } else {
        crate::text(app, "Show widget", "위젯 보이기")
    };
    MenuBuilder::new(app)
        .text("visibility", visibility)
        .text("refresh", crate::text(app, "Refresh now", "지금 새로 읽기"))
        .text("settings", crate::text(app, "Settings", "설정"))
        .separator()
        .text("quit", crate::text(app, "Quit", "끄기"))
        .build()
}

fn update_tray_menu(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY), menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

fn settings_title(app: &AppHandle) -> &'static str {
    crate::text(app, "Fuel Light settings", "Fuel Light 설정")
}

/// The pages update their own words.
pub fn update_language(app: &AppHandle) {
    update_tray_menu(app);
    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.set_title(settings_title(app));
    }
}

fn run_menu_item(app: &AppHandle, item: &str) {
    match item {
        "visibility" if is_visible(app) => hide(app),
        "visibility" => show(app),
        "refresh" => crate::refresh_in_background(app, true),
        "settings" => {
            tauri::async_runtime::spawn(open_settings(app.clone()));
        }
        "quit" => quit(app.clone()),
        _ => {}
    }
}

/// Not on the main thread, which would keep the page waiting inside its own call.
#[tauri::command]
pub async fn show_menu(window: WebviewWindow) -> Result<(), String> {
    menu(window.app_handle())
        .and_then(|menu| window.popup_menu(&menu))
        .map_err(|e| e.to_string())
}

pub fn is_visible(app: &AppHandle) -> bool {
    main_window(app).is_some_and(|win| {
        win.is_visible().unwrap_or(false) && !win.is_minimized().unwrap_or(false)
    })
}

pub fn show(app: &AppHandle) {
    let Some(win) = main_window(app) else { return };
    // The monitors may be arranged differently by now.
    let _ = win.set_position(remembered_position(&crate::settings(app), &screens(&win)));
    let _ = win.unminimize();
    let _ = win.show();
    let _ = win.set_focus();
    update_tray_menu(app);
    // Nobody measured the PC meanwhile.
    let _ = app.state::<AppState>().pc_wanted.send(());
}

fn hide(app: &AppHandle) {
    if let Some(win) = main_window(app) {
        let _ = win.hide();
    }
    update_tray_menu(app);
}

/// The button on the widget, or Alt+F4. Either is easily hit by mistake, so say how
/// to undo it.
#[tauri::command]
pub async fn hide_widget(app: AppHandle) {
    static IS_KNOWN: AtomicBool = AtomicBool::new(false);

    hide(&app);
    if IS_KNOWN.swap(true, Ordering::Relaxed) {
        return;
    }
    let title = crate::text(&app, "The widget is hidden", "위젯을 숨겼습니다");
    let body = crate::text(
        &app,
        "Click its icon at the end of the taskbar, maybe behind ^, to bring it back.",
        "작업 표시줄 끝의 위젯 아이콘(안 보이면 ^ 안)을 누르면 다시 나옵니다.",
    );
    let _ = app.notification().builder().title(title).body(body).show();
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    crate::flush_settings(&app.state::<AppState>());
    app.exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn comes_back_to_the_screen_it_was_on() {
        let screen = |name: &str, left, top, width, height| Screen {
            name: name.into(),
            area: Rect { left, top, right: left + width, bottom: top + height },
            scale: 1.0,
        };
        let all_on =
            [screen("middle", 0, 0, 2560, 1440), screen("upright", 2560, -326, 1080, 1920)];
        // A larger one takes the place of the one in the middle.
        let middle_off =
            [screen("large", 0, 0, 3840, 2160), screen("upright", 3840, -8, 1080, 1920)];
        let upright_off = &middle_off[..1];
        let at = |old: Option<&Screen>, (x, y), screens: &[Screen]| {
            let settings = PublicSettings { x, y, screen: old.cloned(), ..Default::default() };
            let position = remembered_position(&settings, screens);
            (position.x, position.y)
        };
        let upright = Some(&all_on[1]);
        assert_eq!(at(upright, (2680, -95), &all_on), (2680, -95));
        assert_eq!(at(upright, (2680, -95), &middle_off), (3960, 223));
        // Even if one could see it at the old place.
        assert_eq!(at(upright, (2680, 300), &middle_off), (3960, 618));
        assert_eq!(at(upright, (2680, 300), upright_off), (2680, 300));
        assert_eq!(at(upright, (2680, -95), upright_off), (40, 40));
        // Settings of v0.3.0
        assert_eq!(at(None, (2680, -95), &all_on), (2680, -95));
        assert_eq!(at(None, (2680, -95), &middle_off), (40, 40));
    }

    #[test]
    fn grows_away_from_the_nearer_edge() {
        let high = Rect { left: 0, top: 40, right: 780, bottom: 440 };
        assert_eq!(top_after(high, 500, SCREEN), 40);
        let low = Rect { left: 0, top: 640, right: 780, bottom: 1040 };
        assert_eq!(top_after(low, 500, SCREEN), 540);
        assert_eq!(top_after(low, 300, SCREEN), 740);
        assert_eq!(top_after(low, 2000, SCREEN), 0);
    }

    #[test]
    fn settings_open_where_the_widget_stays_visible() {
        let size = PhysicalSize { width: 400, height: 600 };
        let at = |left, top, right, bottom, area| {
            let position = beside(Rect { left, top, right, bottom }, size, area);
            (position.x, position.y)
        };
        assert_eq!(at(40, 40, 820, 440, SCREEN), (832, 40));
        // Not below the screen's lower edge.
        assert_eq!(at(40, 640, 820, 1040, SCREEN), (832, 480));
        assert_eq!(at(1100, 40, 1880, 440, SCREEN), (688, 40));
        // A portrait screen left of the others.
        let portrait = Rect { left: -1080, top: 0, right: 0, bottom: 1920 };
        assert_eq!(at(-900, 100, -120, 500, portrait), (-900, 512));
        assert_eq!(at(-900, 1400, -120, 1800, portrait), (-900, 788));
        // No room anywhere.
        let small = Rect { left: 0, top: 0, right: 1000, bottom: 700 };
        assert_eq!(at(100, 100, 880, 500, small), (300, 50));
    }
}
