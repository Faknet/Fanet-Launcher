use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

pub struct TrayState {
    pub quitting: AtomicBool,
    pub open_item: Mutex<Option<MenuItem<Wry>>>,
    pub quit_item: Mutex<Option<MenuItem<Wry>>>,
}

impl Default for TrayState {
    fn default() -> Self {
        Self {
            quitting: AtomicBool::new(false),
            open_item: Mutex::new(None),
            quit_item: Mutex::new(None),
        }
    }
}

/// Windows Efficiency Mode (EcoQoS + IDLE priority + working-set trim) when hidden to tray.
#[cfg(target_os = "windows")]
pub fn set_efficiency_mode(enable: bool) {
    #[repr(C)]
    struct ProcessPowerThrottlingState {
        version: u32,
        control_mask: u32,
        state_mask: u32,
    }
    const PROCESS_POWER_THROTTLING_CURRENT_VERSION: u32 = 1;
    const PROCESS_POWER_THROTTLING_EXECUTION_SPEED: u32 = 0x1;
    const PROCESS_POWER_THROTTLING_INFO: u32 = 4;
    const IDLE_PRIORITY_CLASS: u32 = 0x0000_0040;
    const NORMAL_PRIORITY_CLASS: u32 = 0x0000_0020;

    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn SetPriorityClass(h_process: isize, dw_priority_class: u32) -> i32;
        fn SetProcessInformation(
            h_process: isize,
            info_class: u32,
            info: *const ProcessPowerThrottlingState,
            info_size: u32,
        ) -> i32;
        fn SetProcessWorkingSetSize(
            h_process: isize,
            min_size: usize,
            max_size: usize,
        ) -> i32;
    }

    unsafe {
        let proc = GetCurrentProcess();
        let state = ProcessPowerThrottlingState {
            version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            control_mask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            state_mask: if enable {
                PROCESS_POWER_THROTTLING_EXECUTION_SPEED
            } else {
                0
            },
        };
        SetProcessInformation(
            proc,
            PROCESS_POWER_THROTTLING_INFO,
            &state,
            std::mem::size_of::<ProcessPowerThrottlingState>() as u32,
        );
        SetPriorityClass(
            proc,
            if enable {
                IDLE_PRIORITY_CLASS
            } else {
                NORMAL_PRIORITY_CLASS
            },
        );
        if enable {
            SetProcessWorkingSetSize(proc, usize::MAX, usize::MAX);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_efficiency_mode(_enable: bool) {}

#[cfg(target_os = "windows")]
fn set_webview_memory_target(app: &AppHandle, low: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows_core::Interface;

    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let level = if low {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
    } else {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
    };
    let _ = win.with_webview(move |wv| unsafe {
        if let Ok(core) = wv.controller().CoreWebView2() {
            if let Ok(wv19) = core.cast::<ICoreWebView2_19>() {
                let _ = wv19.SetMemoryUsageTargetLevel(level);
            }
        }
    });
}

#[cfg(not(target_os = "windows"))]
fn set_webview_memory_target(_app: &AppHandle, _low: bool) {}

pub fn show_main_window(app: &AppHandle) {
    set_efficiency_mode(false);
    set_webview_memory_target(app, false);
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

pub fn hide_to_tray(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
    set_webview_memory_target(app, true);
    set_efficiency_mode(true);
}

pub fn setup_tray(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let open = MenuItem::with_id(app, "open", "Fanet'i A\u{00e7}", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Fanet'i Kapa", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;

    if let Some(st) = app.try_state::<TrayState>() {
        if let Ok(mut g) = st.open_item.lock() {
            *g = Some(open);
        }
        if let Ok(mut g) = st.quit_item.lock() {
            *g = Some(quit);
        }
    }

    let mut builder = TrayIconBuilder::with_id("main")
        .menu(&menu)
        .tooltip("Fanet Launcher")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main_window(app),
            "quit" => {
                if let Some(st) = app.try_state::<TrayState>() {
                    st.quitting.store(true, Ordering::SeqCst);
                }
                // Calisan yerel sunuculara duzgun kapanma komutu gonder (dunya bozulmasini onler)
                if let Some(srv) = app.try_state::<crate::server::ServerState>() {
                    if let Ok(mut map) = srv.stdins.lock() {
                        use std::io::Write as _;
                        for (_, mut stdin) in map.drain() {
                            let _ = stdin.write_all(b"stop\n");
                            let _ = stdin.flush();
                        }
                    }
                }
                set_efficiency_mode(false);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}

#[tauri::command]
pub fn set_tray_lang(
    state: tauri::State<'_, TrayState>,
    open_label: String,
    quit_label: String,
) -> Result<(), String> {
    let open = open_label.trim();
    let quit = quit_label.trim();
    if !open.is_empty() {
        if let Ok(g) = state.open_item.lock() {
            if let Some(item) = g.as_ref() {
                let _ = item.set_text(open);
            }
        }
    }
    if !quit.is_empty() {
        if let Ok(g) = state.quit_item.lock() {
            if let Some(item) = g.as_ref() {
                let _ = item.set_text(quit);
            }
        }
    }
    Ok(())
}
