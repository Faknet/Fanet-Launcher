use std::fs;
use std::path::PathBuf;

use crate::minecraft::{fanet_root as data_dir, is_valid_version};

pub mod auth;
pub mod instance;
pub mod java;
pub mod loader;
pub mod launcher;
pub mod launcher_import;
pub mod minecraft;
pub mod modsearch;
pub mod mrpack;
pub mod server;
pub mod settings;
pub mod skins;
pub mod tray;

// ---------- Profil modeli ----------
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub version: String,
    pub loader: String,
    #[serde(default)]
    pub created_at: i64,
    /// Kurulmus yukleyici surum id'si (orn "1.21.4-fabric-0.16.10"). None = kurulmadi.
    #[serde(default)]
    pub loader_version: Option<String>,
    /// Favori sunucu (host:port) — 1.20+ hizli katilma.
    #[serde(default)]
    pub server: Option<String>,
    #[serde(default)]
    pub last_played: Option<i64>,
    #[serde(default)]
    pub play_minutes: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NewProfile {
    pub name: String,
    pub version: String,
    pub loader: String,
}

// ---------- Veri klasörü: %APPDATA%/fanet ----------

fn profiles_file(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("profiles.json"))
}

pub(crate) fn read_profiles(app: &tauri::AppHandle) -> Result<Vec<Profile>, String> {
    let file = profiles_file(app)?;
    if !file.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(&file).map_err(|e| format!("okunamadi: {e}"))?;
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(&raw).map_err(|e| format!("json bozuk: {e}"))
}

pub(crate) fn write_profiles(app: &tauri::AppHandle, profiles: &[Profile]) -> Result<(), String> {
    let file = profiles_file(app)?;
    let raw = serde_json::to_string_pretty(profiles).map_err(|e| format!("json yazilamadi: {e}"))?;
    // Atomik yazma: once tmp'ya yaz, sonra rename et (crash'te yarim dosya kalmaz)
    let tmp = file.with_extension("json.tmp");
    fs::write(&tmp, raw).map_err(|e| format!("dosya yazilamadi: {e}"))?;
    fs::rename(&tmp, &file).map_err(|e| format!("dosya tasinamadi: {e}"))?;
    Ok(())
}

fn is_valid_loader(loader: &str) -> bool {
    matches!(loader, "vanilla" | "fabric" | "forge")
}

// ---------- Komutlar ----------
#[tauri::command]
fn list_profiles(app: tauri::AppHandle) -> Result<Vec<Profile>, String> {
    read_profiles(&app)
}

#[tauri::command]
fn create_profile(app: tauri::AppHandle, input: NewProfile) -> Result<Profile, String> {
    let name = input.name.trim().to_string();
    let name_len = name.chars().count();
    if name_len < 1 || name_len > 32 {
        return Err("profil adi 1-32 karakter olmali".into());
    }
    if !is_valid_loader(&input.loader) {
        return Err("gecersiz yukleyici".into());
    }
    if !is_valid_version(&input.version) {
        return Err("gecersiz surum".into());
    }
    let mut profiles = read_profiles(&app)?;
    if profiles.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
        return Err("bu isimde profil zaten var".into());
    }
    let profile = Profile {
        id: uuid_simple(),
        name,
        version: input.version,
        loader: input.loader,
        created_at: chrono_now(),
        loader_version: None,
        server: None,
        last_played: None,
        play_minutes: 0,
    };
    profiles.push(profile.clone());
    write_profiles(&app, &profiles)?;
    Ok(profile)
}

#[tauri::command]
fn delete_profile(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let mut profiles = read_profiles(&app)?;
    let before = profiles.len();
    profiles.retain(|p| p.id != id);
    if profiles.len() == before {
        return Err("profil bulunamadi".into());
    }
    write_profiles(&app, &profiles)
}

/// Klasoru ic ice kopyalar (profil kopyalama icin).
fn copy_dir_all(src: &std::path::Path, dest: &std::path::Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
    for e in fs::read_dir(src).map_err(|e| format!("klasor okunamadi: {e}"))? {
        let e = e.map_err(|e| format!("klasor okunamadi: {e}"))?;
        let (s, d) = (e.path(), dest.join(e.file_name()));
        if s.is_dir() {
            copy_dir_all(&s, &d)?;
        } else {
            fs::copy(&s, &d).map_err(|e| format!("kopyalanamadi: {e}"))?;
        }
    }
    Ok(())
}

/// Profili ornek klasoruyle birlikte kopyalar. Yeni profili dondurur.
#[tauri::command]
fn duplicate_profile(app: tauri::AppHandle, id: String) -> Result<Profile, String> {
    let mut profiles = read_profiles(&app)?;
    let src = profiles
        .iter()
        .find(|p| p.id == id)
        .ok_or("profil bulunamadi")?
        .clone();
    // Isim: 32 karakter sinirina sigdir ("Ad (kopya)", cakismada " (2)" eki)
    let suffix = " (kopya)";
    let take = 32usize.saturating_sub(suffix.chars().count());
    let base: String = src.name.chars().take(take).collect();
    let mut name = format!("{base}{suffix}");
    let mut n = 2;
    while profiles.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
        let extra = format!(" ({n})");
        let keep = 32usize
            .saturating_sub(suffix.chars().count() + extra.chars().count());
        let trimmed: String = base.chars().take(keep).collect();
        name = format!("{trimmed}{suffix}{extra}");
        n += 1;
    }
    let mut dup = src.clone();
    dup.id = uuid_simple();
    dup.name = name;
    dup.created_at = chrono_now();
    dup.last_played = None;
    dup.play_minutes = 0;
    // Ornek klasoru varsa kopyala (yoksa profil yine olusur)
    let src_dir = crate::instance::instance_dir(&app, &src.id)?;
    if src_dir.is_dir() {
        let dest_dir = crate::instance::instance_dir(&app, &dup.id)?;
        copy_dir_all(&src_dir, &dest_dir)?;
    }
    profiles.push(dup.clone());
    write_profiles(&app, &profiles)?;
    Ok(dup)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UpdateProfile {
    pub id: String,
    pub name: String,
    pub version: String,
    pub loader: String,
    #[serde(default)]
    pub server: Option<String>,
}

#[tauri::command]
fn update_profile(app: tauri::AppHandle, input: UpdateProfile) -> Result<Profile, String> {
    let name = input.name.trim().to_string();
    let name_len = name.chars().count();
    if name_len < 1 || name_len > 32 {
        return Err("profil adi 1-32 karakter olmali".into());
    }
    if !is_valid_loader(&input.loader) {
        return Err("gecersiz yukleyici".into());
    }
    if !is_valid_version(&input.version) {
        return Err("gecersiz surum".into());
    }
    let mut profiles = read_profiles(&app)?;
    let pos = profiles.iter().position(|p| p.id == input.id);
    let Some(i) = pos else {
        return Err("profil bulunamadi".into());
    };
    if profiles
        .iter()
        .any(|p| p.id != input.id && p.name.eq_ignore_ascii_case(&name))
    {
        return Err("bu isimde profil zaten var".into());
    }
    // Surum/yukleyici degistiyse eski yukleyici kurumu artik gecersiz
    if profiles[i].version != input.version || profiles[i].loader != input.loader {
        profiles[i].loader_version = None;
    }
    profiles[i].name = name;
    profiles[i].version = input.version;
    profiles[i].loader = input.loader;
    profiles[i].server = input
        .server
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let updated = profiles[i].clone();
    write_profiles(&app, &profiles)?;
    Ok(updated)
}

#[tauri::command]
fn system_locale() -> String {
    #[cfg(target_os = "windows")]
    {
        extern "system" {
            fn GetUserDefaultLocaleName(lp_locale_name: *mut u16, cch_locale_name: i32) -> i32;
        }
        let mut buf = [0u16; 85];
        let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        if n > 1 {
            return String::from_utf16_lossy(&buf[..(n as usize - 1)]);
        }
    }
    std::env::var("LANG")
        .or_else(|_| std::env::var("LC_ALL"))
        .unwrap_or_else(|_| "en-US".into())
}

#[tauri::command]
fn get_data_dir(app: tauri::AppHandle) -> Result<String, String> {
    Ok(data_dir(&app)?.to_string_lossy().to_string())
}

// Cakismaya dayanikli id ureteci (UUID v4)
fn uuid_simple() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn chrono_now() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(server::ServerState::default())
        .manage(tray::TrayState::default())
        .setup(|app| {
            tray::setup_tray(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                use std::sync::atomic::Ordering;
                use tauri::Manager;
                let quitting = window
                    .app_handle()
                    .try_state::<tray::TrayState>()
                    .is_some_and(|st| st.quitting.load(Ordering::SeqCst));
                if !quitting {
                    api.prevent_close();
                    tray::hide_to_tray(window.app_handle());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            list_profiles,
            create_profile,
            update_profile,
            delete_profile,
            duplicate_profile,
            get_data_dir,
            system_locale,
            java::detect_java,
            settings::get_settings,
            settings::save_settings,
            minecraft::list_minecraft_versions,
            minecraft::resolve_version,
            minecraft::install_status,
            minecraft::download_minecraft,
            auth::auth_status,
            auth::ms_login,
            auth::launch_session,
            auth::legacy_login_url,
            auth::legacy_login,
            auth::ms_login_start,
            auth::ms_login_complete,
            auth::ms_logout,
            auth::active_cape,
            auth::upload_skin,
            launcher::launch_game
        ,
            instance::list_instance_mods,
            instance::set_mod_enabled,
            instance::delete_mod,
            instance::list_instance_dir,
            instance::read_instance_file,
            modsearch::search_mods,
            modsearch::install_mod_file,
            modsearch::project_details,
            modsearch::project_versions,
            modsearch::download_mod,
            modsearch::install_shaders,
            mrpack::import_mrpack,
            mrpack::install_modrinth_modpack,
            mrpack::export_mrpack,
            skins::list_skins,
            skins::add_skin,
            skins::wear_skin,
            skins::delete_skin,
            skins::replace_skin,
            skins::set_skin_variant,
            skins::skin_image,
            server::list_servers,
            server::list_servers_overview,
            server::create_server,
            server::download_server,
            server::server_eula,
            server::set_server_kind,
            server::server_installed,
            server::set_server_eula,
            server::server_running,
            server::start_server,
            server::stop_server,
            server::restart_server,
            server::server_command,
            server::server_address,
            server::read_server_log,
            server::delete_server,
            server::server_files,
            server::server_read_file,
            server::server_save_file,
            server::server_mkdir,
            server::server_delete_path,
            server::system_memory_mb,
            server::server_stats,
            server::pick_server_icon,
            server::server_icon,
            instance::backup_worlds,
            instance::create_world,
            instance::delete_world,
            instance::rename_world,
            instance::backup_world,
            instance::export_world,
            instance::world_info,
            instance::list_all_screenshots,
            instance::list_backups,
            instance::restore_backup,
            loader::install_loader,
            launcher_import::scan_launchers,
            launcher_import::import_launcher_profile,
            tray::set_tray_lang
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
