use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{
    image::Image,
    menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

use crate::commands::{agent_profiles, hosts_file, proxy};

const TRAY_ID: &str = "main";
const SCHEME_PREFIX: &str = "hosts-scheme:";
const PROXY_PREFIX: &str = "proxy-profile:";
/// "agent-profile:<agent>:<profile id>"
const AGENT_PREFIX: &str = "agent-profile:";

static PROXY_BUSY: AtomicBool = AtomicBool::new(false);
static AGENT_BUSY: AtomicBool = AtomicBool::new(false);

struct MenuGroup {
    items: Vec<(String, String)>,
    active_id: Option<String>,
}

struct AgentMenuGroup {
    agent: &'static str,
    label: &'static str,
    group: MenuGroup,
}

struct MenuSnapshot {
    hosts: Option<MenuGroup>,
    proxies: Option<MenuGroup>,
    agents: Vec<AgentMenuGroup>,
}

fn collect_menu_snapshot() -> MenuSnapshot {
    let hosts = hosts_file::load_state().ok().map(|s| MenuGroup {
        items: s.schemes.into_iter().map(|sc| (sc.id, sc.name)).collect(),
        active_id: s.active_id,
    });
    let proxies = proxy::load_menu_data()
        .ok()
        .filter(|(list, _)| !list.is_empty())
        .map(|(list, active_id)| MenuGroup {
            items: list.into_iter().map(|p| (p.id, p.name)).collect(),
            active_id,
        });

    let mut agents = Vec::new();
    for (agent, label) in [("claude", "Claude Code"), ("codex", "Codex")] {
        if let Some(list) = agent_profiles::load_menu_data(agent) {
            agents.push(AgentMenuGroup {
                agent,
                label,
                group: MenuGroup {
                    items: list.items,
                    active_id: list.current_id,
                },
            });
        }
    }

    MenuSnapshot { hosts, proxies, agents }
}

fn build_menu_from_snapshot(app: &AppHandle, snap: &MenuSnapshot) -> tauri::Result<Menu<tauri::Wry>> {
    let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let show_i = MenuItem::with_id(app, "show", "Show", true, None::<&str>)?;
    let hide_i = MenuItem::with_id(app, "hide", "Hide", true, None::<&str>)?;

    let mut scheme_items: Vec<Box<dyn IsMenuItem<tauri::Wry>>> = Vec::new();
    match &snap.hosts {
        Some(group) if !group.items.is_empty() => {
            for (id, name) in &group.items {
                let active = group.active_id.as_deref() == Some(id.as_str());
                scheme_items.push(Box::new(CheckMenuItem::with_id(
                    app,
                    format!("{}{}", SCHEME_PREFIX, id),
                    name,
                    true,
                    active,
                    None::<&str>,
                )?));
            }
        }
        _ => scheme_items.push(Box::new(MenuItem::with_id(
            app,
            "hosts-none",
            "No schemes",
            false,
            None::<&str>,
        )?)),
    }
    let scheme_refs: Vec<&dyn IsMenuItem<tauri::Wry>> =
        scheme_items.iter().map(|i| i.as_ref()).collect();
    let hosts_menu = Submenu::with_items(app, "Hosts schemes", true, &scheme_refs)?;

    let separator = PredefinedMenuItem::separator(app)?;
    let mut items: Vec<&dyn IsMenuItem<tauri::Wry>> =
        vec![&show_i, &hide_i, &separator, &hosts_menu];

    let proxy_menu = match &snap.proxies {
        Some(group) if !group.items.is_empty() => {
            let active = group.active_id.as_deref();
            let mut entries = vec![CheckMenuItem::with_id(
                app,
                format!("{}{}", PROXY_PREFIX, proxy::DIRECT_ID),
                "Direct (no proxy)",
                true,
                active == Some(proxy::DIRECT_ID),
                None::<&str>,
            )?];
            for (id, name) in &group.items {
                entries.push(CheckMenuItem::with_id(
                    app,
                    format!("{}{}", PROXY_PREFIX, id),
                    name,
                    true,
                    active == Some(id.as_str()),
                    None::<&str>,
                )?);
            }
            let refs: Vec<&dyn IsMenuItem<tauri::Wry>> =
                entries.iter().map(|i| i as &dyn IsMenuItem<tauri::Wry>).collect();
            Some(Submenu::with_items(app, "Proxy", true, &refs)?)
        }
        _ => None,
    };
    if let Some(menu) = &proxy_menu {
        items.push(menu);
    }

    let mut agent_menus = Vec::new();
    for entry in &snap.agents {
        let mut entries = Vec::new();
        for (id, name) in &entry.group.items {
            entries.push(CheckMenuItem::with_id(
                app,
                format!("{}{}:{}", AGENT_PREFIX, entry.agent, id),
                name,
                true,
                entry.group.active_id.as_deref() == Some(id.as_str()),
                None::<&str>,
            )?);
        }
        let refs: Vec<&dyn IsMenuItem<tauri::Wry>> =
            entries.iter().map(|i| i as &dyn IsMenuItem<tauri::Wry>).collect();
        agent_menus.push(Submenu::with_items(app, entry.label, true, &refs)?);
    }
    for menu in &agent_menus {
        items.push(menu);
    }

    let separator2 = PredefinedMenuItem::separator(app)?;
    items.push(&separator2);
    items.push(&quit_i);
    Menu::with_items(app, &items)
}

#[cfg(target_os = "macos")]
fn set_dock_visible(app: &AppHandle, visible: bool) {
    let _ = app.run_on_main_thread(move || {
        use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
        use objc2_foundation::MainThreadMarker;
        if let Some(mtm) = MainThreadMarker::new() {
            let ns_app = NSApplication::sharedApplication(mtm);
            let policy = if visible {
                NSApplicationActivationPolicy::Regular
            } else {
                NSApplicationActivationPolicy::Accessory
            };
            ns_app.setActivationPolicy(policy);
        }
    });
}

#[cfg(not(target_os = "macos"))]
fn set_dock_visible(_app: &AppHandle, _visible: bool) {}

/// Show, unminimize, and focus the main window (also called by single-instance activation).
pub fn show_main_window(app: &AppHandle) {
    set_dock_visible(app, true);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Hide the main window to the system tray.
pub fn hide_main_window(app: &AppHandle) {
    set_dock_visible(app, false);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

/// Rebuild the tray menu asynchronously off the Tokio worker pool.
pub fn refresh_menu_async(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Ok(snap) = tauri::async_runtime::spawn_blocking(collect_menu_snapshot).await else {
            return;
        };
        let app_for_ui = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(tray) = app_for_ui.tray_by_id(TRAY_ID) {
                if let Ok(menu) = build_menu_from_snapshot(&app_for_ui, &snap) {
                    let _ = tray.set_menu(Some(menu));
                }
            }
        });
    });
}

fn apply_scheme_from_tray(app: &AppHandle, id: String) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = hosts_file::apply_scheme(id).await;
        refresh_menu_async(&app);
        let _ = app.emit(hosts_file::STATE_CHANGED_EVENT, ());
        if let Err(e) = result {
            app.dialog()
                .message(e)
                .title("SSHUI")
                .kind(MessageDialogKind::Error)
                .show(|_| {});
        }
    });
}

fn apply_agent_profile_from_tray(app: &AppHandle, agent: String, id: String) {
    if AGENT_BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let result =
            tauri::async_runtime::spawn_blocking(move || agent_profiles::apply_blocking(&agent, &id))
                .await;
        AGENT_BUSY.store(false, Ordering::SeqCst);
        refresh_menu_async(&app);
        let _ = app.emit(agent_profiles::CHANGED_EVENT, ());
        let error = match result {
            Ok(Ok(())) => None,
            Ok(Err(e)) => Some(e),
            Err(e) => Some(e.to_string()),
        };
        if let Some(e) = error {
            app.dialog()
                .message(e)
                .title("SSHUI")
                .kind(MessageDialogKind::Error)
                .show(|_| {});
        }
    });
}

fn apply_proxy_from_tray(app: &AppHandle, id: String) {
    if PROXY_BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = tauri::async_runtime::spawn_blocking(move || proxy::apply_blocking(&id)).await;
        PROXY_BUSY.store(false, Ordering::SeqCst);
        refresh_menu_async(&app);
        let _ = app.emit(proxy::STATE_CHANGED_EVENT, ());
        let failures: Vec<String> = match result {
            Ok(Ok(results)) => results
                .into_iter()
                .filter(|r| !r.ok)
                .map(|r| format!("{}: {}", r.target, r.message))
                .collect(),
            Ok(Err(e)) => vec![e],
            Err(e) => vec![e.to_string()],
        };
        if !failures.is_empty() {
            app.dialog()
                .message(failures.join("\n"))
                .title("SSHUI")
                .kind(MessageDialogKind::Error)
                .show(|_| {});
        }
    });
}

pub fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let snap = collect_menu_snapshot();
    let menu = build_menu_from_snapshot(app, &snap)?;
    let icon = Image::from_bytes(include_bytes!("../icons/icon.png"))?;

    let _tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("SSHUI")
        .menu(&menu)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            id if id.starts_with(SCHEME_PREFIX) => {
                apply_scheme_from_tray(app, id[SCHEME_PREFIX.len()..].to_string());
            }
            id if id.starts_with(AGENT_PREFIX) => {
                if let Some((agent, profile)) = id[AGENT_PREFIX.len()..].split_once(':') {
                    apply_agent_profile_from_tray(app, agent.to_string(), profile.to_string());
                }
            }
            id if id.starts_with(PROXY_PREFIX) => {
                apply_proxy_from_tray(app, id[PROXY_PREFIX.len()..].to_string());
            }
            "quit" => {
                // Explicitly remove tray icon before exit so Windows clears it immediately
                if let Some(tray) = app.remove_tray_by_id(TRAY_ID) {
                    drop(tray);
                }
                app.exit(0);
            }
            "show" => show_main_window(app),
            "hide" => hide_main_window(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    if window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false) {
                        hide_main_window(app);
                    } else {
                        show_main_window(app);
                    }
                }
            }
        })
        .build(app)?;

    Ok(())
}
