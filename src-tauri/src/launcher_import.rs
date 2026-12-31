use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::minecraft::is_valid_version;
use crate::{chrono_now, read_profiles, uuid_simple, write_profiles, Profile};

// ---------- Dis launcher tarayici & profil aktarici ----------
// Desteklenenler: Modrinth App, CurseForge, Prism Launcher, MultiMC, ATLauncher,
// Resmi Minecraft Launcher (.minecraft). Yalnizca metadata okur (hizli tarama);
// aktarimda yalnizca kullanici icerigi (mods/saves/config/packs/ayarlar) kopyalanir.

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalProfile {
    pub launcher: String,
    pub launcher_id: String,
    pub name: String,
    pub version: String,
    pub loader: String,
    pub raw_loader: String,
    pub game_dir: String,
    pub mod_count: usize,
    pub world_count: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ImportProfileReq {
    pub name: String,
    pub version: String,
    pub loader: String,
    pub game_dir: String,
    #[serde(default)]
    pub fallback_version: Option<String>,
}

const CONTENT_DIRS: &[&str] = &[
    "mods",
    "saves",
    "config",
    "resourcepacks",
    "shaderpacks",
    "screenshots",
    "datapacks",
];

const CONTENT_FILES: &[&str] = &[
    "options.txt",
    "servers.dat",
    "optionsof.txt",
    "optionsshaders.txt",
];

fn normalize_loader(raw: &str) -> (String, String) {
    let low = raw.trim().to_lowercase();
    if low.is_empty() || low == "vanilla" {
        ("vanilla".into(), "vanilla".into())
    } else if low.contains("fabric") {
        ("fabric".into(), "fabric".into())
    } else if low.contains("neoforge") {
        ("vanilla".into(), "neoforge".into())
    } else if low.contains("forge") {
        ("forge".into(), "forge".into())
    } else if low.contains("quilt") {
        ("vanilla".into(), "quilt".into())
    } else {
        ("vanilla".into(), low)
    }
}

/// Resmi launcher `lastVersionId` dizesinden (surum, yukleyici) cikarir.
fn parse_official_version_id(id: &str) -> (String, String, String) {
    let s = id.trim();
    if s.is_empty() || s == "latest-release" || s == "latest-snapshot" {
        return (String::new(), "vanilla".into(), "vanilla".into());
    }
    // fabric-loader-0.16.10-1.21.4
    if let Some(rest) = s.strip_prefix("fabric-loader-") {
        if let Some(ver) = rest.rsplit('-').next() {
            if is_valid_version(ver) && ver.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                return (ver.into(), "fabric".into(), "fabric".into());
            }
        }
        return (String::new(), "fabric".into(), "fabric".into());
    }
    // quilt-loader-0.26.0-1.20.1
    if let Some(rest) = s.strip_prefix("quilt-loader-") {
        let ver = rest
            .rsplit('-')
            .next()
            .filter(|v| is_valid_version(v) && v.chars().next().is_some_and(|c| c.is_ascii_digit()))
            .unwrap_or("");
        return (ver.into(), "vanilla".into(), "quilt".into());
    }
    // 1.20.1-forge-47.2.0 / 1.20.1-Forge_47.2.0
    let low = s.to_lowercase();
    if let Some(pos) = low.find("-neoforge") {
        let ver = &s[..pos];
        if is_valid_version(ver) {
            return (ver.into(), "vanilla".into(), "neoforge".into());
        }
    }
    if let Some(pos) = low.find("-forge") {
        let ver = &s[..pos];
        if is_valid_version(ver) {
            return (ver.into(), "forge".into(), "forge".into());
        }
    }
    // neoforge-21.1.77 -> 1.21.1
    if let Some(rest) = low.strip_prefix("neoforge-") {
        let parts: Vec<&str> = rest.split('.').collect();
        if parts.len() >= 2 && parts[0].chars().all(|c| c.is_ascii_digit()) && parts[1].chars().all(|c| c.is_ascii_digit()) {
            let ver = if parts[1] == "0" {
                format!("1.{}", parts[0])
            } else {
                format!("1.{}.{}", parts[0], parts[1])
            };
            return (ver, "vanilla".into(), "neoforge".into());
        }
        return (String::new(), "vanilla".into(), "neoforge".into());
    }
    if is_valid_version(s) && s.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        // 1.20.1-OptiFine_HD_U_I5 gibi ekleri temizle
        let base = s.split('-').next().unwrap_or(s);
        if is_valid_version(base) {
            return (base.into(), "vanilla".into(), "vanilla".into());
        }
    }
    (String::new(), "vanilla".into(), "vanilla".into())
}

fn count_dir_items(dir: &Path) -> (usize, usize) {
    let mod_count = fs::read_dir(dir.join("mods"))
        .ok()
        .map(|rd| {
            rd.flatten()
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().to_lowercase();
                    n.ends_with(".jar") || n.ends_with(".jar.disabled")
                })
                .count()
        })
        .unwrap_or(0);
    let world_count = fs::read_dir(dir.join("saves"))
        .ok()
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                .count()
        })
        .unwrap_or(0);
    (mod_count, world_count)
}

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn push_unique(
    out: &mut Vec<ExternalProfile>,
    seen: &mut HashSet<PathBuf>,
    launcher: &str,
    launcher_id: &str,
    name: String,
    version: String,
    loader: String,
    raw_loader: String,
    game_dir: PathBuf,
) {
    if !game_dir.is_dir() {
        return;
    }
    let key = fs::canonicalize(&game_dir).unwrap_or_else(|_| game_dir.clone());
    // Ayni klasor ayni launcher icinde iki kez cikmasin (resmi launcher'da farkli profiller .minecraft'i paylasabilir)
    if launcher_id != "official" && !seen.insert(key) {
        return;
    }
    let name = name.trim().to_string();
    if name.is_empty() {
        return;
    }
    let (mod_count, world_count) = count_dir_items(&game_dir);
    out.push(ExternalProfile {
        launcher: launcher.into(),
        launcher_id: launcher_id.into(),
        name,
        version,
        loader,
        raw_loader,
        game_dir: game_dir.to_string_lossy().to_string(),
        mod_count,
        world_count,
    });
}

// ---------- Windows yerlesik winsqlite3.dll okuyucu (Modrinth app.db icin) ----------
#[cfg(target_os = "windows")]
mod win_sqlite {
    use std::ffi::{c_char, c_int, c_void, CStr, CString};
    use std::path::Path;

    const SQLITE_OK: c_int = 0;
    const SQLITE_ROW: c_int = 100;
    const SQLITE_OPEN_READONLY: c_int = 0x0000_0001;
    const SQLITE_OPEN_URI: c_int = 0x0000_0040;

    type OpenV2 =
        unsafe extern "system" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
    type PrepareV2 = unsafe extern "system" fn(
        *mut c_void,
        *const c_char,
        c_int,
        *mut *mut c_void,
        *mut *const c_char,
    ) -> c_int;
    type Step = unsafe extern "system" fn(*mut c_void) -> c_int;
    type ColumnText = unsafe extern "system" fn(*mut c_void, c_int) -> *const u8;
    type Finalize = unsafe extern "system" fn(*mut c_void) -> c_int;
    type CloseV2 = unsafe extern "system" fn(*mut c_void) -> c_int;

    extern "system" {
        fn LoadLibraryA(name: *const c_char) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, proc: *const c_char) -> *mut c_void;
        fn FreeLibrary(module: *mut c_void) -> c_int;
    }

    pub(crate) struct Row {
        pub path: String,
        pub name: String,
        pub game_version: String,
        pub mod_loader: String,
    }

    unsafe fn sym<T>(lib: *mut c_void, name: &[u8]) -> Option<T> {
        let p = GetProcAddress(lib, name.as_ptr() as *const c_char);
        if p.is_null() {
            None
        } else {
            Some(std::mem::transmute_copy(&p))
        }
    }

    unsafe fn col_str(column_text: ColumnText, stmt: *mut c_void, idx: c_int) -> String {
        let ptr = column_text(stmt, idx);
        if ptr.is_null() {
            String::new()
        } else {
            CStr::from_ptr(ptr as *const c_char)
                .to_string_lossy()
                .to_string()
        }
    }

    fn query_once(
        open_v2: OpenV2,
        prepare_v2: PrepareV2,
        step: Step,
        column_text: ColumnText,
        finalize: Finalize,
        close_v2: CloseV2,
        target: &str,
        flags: c_int,
    ) -> Option<Vec<Row>> {
        let c_target = CString::new(target).ok()?;
        let sql = CString::new("SELECT path, name, game_version, mod_loader FROM profiles").ok()?;
        let mut db: *mut c_void = std::ptr::null_mut();
        let rc = unsafe { open_v2(c_target.as_ptr(), &mut db, flags, std::ptr::null()) };
        if rc != SQLITE_OK || db.is_null() {
            if !db.is_null() {
                unsafe { close_v2(db) };
            }
            return None;
        }
        let mut stmt: *mut c_void = std::ptr::null_mut();
        let prc = unsafe { prepare_v2(db, sql.as_ptr(), -1, &mut stmt, std::ptr::null_mut()) };
        if prc != SQLITE_OK || stmt.is_null() {
            unsafe { close_v2(db) };
            return None;
        }
        let mut rows = Vec::new();
        loop {
            let src = unsafe { step(stmt) };
            if src == SQLITE_ROW {
                rows.push(Row {
                    path: unsafe { col_str(column_text, stmt, 0) },
                    name: unsafe { col_str(column_text, stmt, 1) },
                    game_version: unsafe { col_str(column_text, stmt, 2) },
                    mod_loader: unsafe { col_str(column_text, stmt, 3) },
                });
            } else {
                break;
            }
        }
        unsafe {
            finalize(stmt);
            close_v2(db);
        }
        Some(rows)
    }

    pub(crate) fn read_modrinth_profiles(db_path: &Path) -> Vec<Row> {
        let lib = unsafe { LoadLibraryA(b"winsqlite3.dll\0".as_ptr() as *const c_char) };
        if lib.is_null() {
            return Vec::new();
        }
        let res = unsafe {
            let (Some(open_v2), Some(prepare_v2), Some(step), Some(column_text), Some(finalize), Some(close_v2)) = (
                sym::<OpenV2>(lib, b"sqlite3_open_v2\0"),
                sym::<PrepareV2>(lib, b"sqlite3_prepare_v2\0"),
                sym::<Step>(lib, b"sqlite3_step\0"),
                sym::<ColumnText>(lib, b"sqlite3_column_text\0"),
                sym::<Finalize>(lib, b"sqlite3_finalize\0"),
                sym::<CloseV2>(lib, b"sqlite3_close_v2\0"),
            ) else {
                FreeLibrary(lib);
                return Vec::new();
            };

            let raw = db_path.to_string_lossy().to_string();
            let direct = query_once(
                open_v2,
                prepare_v2,
                step,
                column_text,
                finalize,
                close_v2,
                &raw,
                SQLITE_OPEN_READONLY,
            );
            match direct {
                Some(rows) => rows,
                None => {
                    // WAL / kilitli DB yedegi: immutable URI ile salt okunur ac
                    let uri = format!(
                        "file:{}?immutable=1",
                        raw.replace('\\', "/").replace('?', "%3F").replace('#', "%23")
                    );
                    query_once(
                        open_v2,
                        prepare_v2,
                        step,
                        column_text,
                        finalize,
                        close_v2,
                        &uri,
                        SQLITE_OPEN_READONLY | SQLITE_OPEN_URI,
                    )
                    .unwrap_or_default()
                }
            }
        };
        unsafe { FreeLibrary(lib) };
        res
    }
}

fn scan_modrinth_root(root: &Path, out: &mut Vec<ExternalProfile>, seen: &mut HashSet<PathBuf>) {
    if !root.is_dir() {
        return;
    }
    let profiles_dir = root.join("profiles");
    let db_path = root.join("app.db");
    #[cfg(target_os = "windows")]
    if db_path.is_file() {
        for row in win_sqlite::read_modrinth_profiles(&db_path) {
            if row.path.trim().is_empty() {
                continue;
            }
            let p = PathBuf::from(&row.path);
            let dir = if p.is_absolute() {
                p
            } else {
                profiles_dir.join(&row.path)
            };
            let (loader, raw_loader) = normalize_loader(&row.mod_loader);
            let ver = if is_valid_version(row.game_version.trim()) {
                row.game_version.trim().to_string()
            } else {
                String::new()
            };
            let name = if row.name.trim().is_empty() {
                row.path.clone()
            } else {
                row.name
            };
            push_unique(
                out,
                seen,
                "Modrinth App",
                "modrinth",
                name,
                ver,
                loader,
                raw_loader,
                dir,
            );
        }
    }

    // Eski Theseus profile.json veya app.db okunamazsa klasor taramasi
    let Ok(rd) = fs::read_dir(&profiles_dir) else {
        return;
    };
    for e in rd.flatten() {
        let dir = e.path();
        if !dir.is_dir() {
            continue;
        }
        let folder_name = e.file_name().to_string_lossy().to_string();
        let mut name = folder_name.clone();
        let mut version = String::new();
        let mut raw_loader_in = String::new();
        if let Ok(raw) = fs::read_to_string(dir.join("profile.json")) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                let meta = v.get("metadata").unwrap_or(&v);
                if let Some(n) = meta.get("name").and_then(|x| x.as_str()) {
                    if !n.trim().is_empty() {
                        name = n.trim().to_string();
                    }
                }
                if let Some(gv) = meta.get("game_version").and_then(|x| x.as_str()) {
                    if is_valid_version(gv) {
                        version = gv.to_string();
                    }
                }
                if let Some(ld) = meta
                    .get("loader")
                    .or_else(|| meta.get("mod_loader"))
                    .and_then(|x| x.as_str())
                {
                    raw_loader_in = ld.to_string();
                }
            }
        } else if !dir.join("mods").is_dir()
            && !dir.join("saves").is_dir()
            && !dir.join("options.txt").is_file()
        {
            continue;
        }
        if raw_loader_in.is_empty() && dir.join(".fabric").is_dir() {
            raw_loader_in = "fabric".into();
        }
        let (loader, raw_loader) = normalize_loader(&raw_loader_in);
        push_unique(
            out,
            seen,
            "Modrinth App",
            "modrinth",
            name,
            version,
            loader,
            raw_loader,
            dir,
        );
    }
}

fn scan_curseforge_dir(root: &Path, out: &mut Vec<ExternalProfile>, seen: &mut HashSet<PathBuf>) {
    let Ok(rd) = fs::read_dir(root) else { return };
    for e in rd.flatten() {
        let dir = e.path();
        if !dir.is_dir() {
            continue;
        }
        let meta_path = dir.join("minecraftinstance.json");
        let Ok(raw) = fs::read_to_string(&meta_path) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let name = v
            .get("name")
            .and_then(|x| x.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| e.file_name().to_string_lossy().to_string());
        let version = v
            .get("gameVersion")
            .and_then(|x| x.as_str())
            .filter(|s| is_valid_version(s))
            .unwrap_or("")
            .to_string();
        let loader_str = v
            .pointer("/baseModLoader/name")
            .and_then(|x| x.as_str())
            .unwrap_or("vanilla");
        let (loader, raw_loader) = normalize_loader(loader_str);
        push_unique(
            out,
            seen,
            "CurseForge",
            "curseforge",
            name,
            version,
            loader,
            raw_loader,
            dir,
        );
    }
}

fn scan_mmc_dir(
    root: &Path,
    launcher: &str,
    launcher_id: &str,
    out: &mut Vec<ExternalProfile>,
    seen: &mut HashSet<PathBuf>,
) {
    let Ok(rd) = fs::read_dir(root) else { return };
    for e in rd.flatten() {
        let dir = e.path();
        if !dir.is_dir() {
            continue;
        }
        let cfg_path = dir.join("instance.cfg");
        let pack_path = dir.join("mmc-pack.json");
        if !cfg_path.is_file() && !pack_path.is_file() {
            continue;
        }
        let mut name = e.file_name().to_string_lossy().to_string();
        if let Ok(cfg) = fs::read_to_string(&cfg_path) {
            for line in cfg.lines() {
                if let Some(val) = line.strip_prefix("name=") {
                    if !val.trim().is_empty() {
                        name = val.trim().to_string();
                    }
                    break;
                }
            }
        }
        let mut version = String::new();
        let mut loader_raw = String::from("vanilla");
        if let Ok(raw) = fs::read_to_string(&pack_path) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(comps) = v.get("components").and_then(|x| x.as_array()) {
                    for c in comps {
                        let uid = c.get("uid").and_then(|x| x.as_str()).unwrap_or("");
                        let ver = c.get("version").and_then(|x| x.as_str()).unwrap_or("");
                        match uid {
                            "net.minecraft" if is_valid_version(ver) => version = ver.to_string(),
                            "net.fabricmc.fabric-loader" => loader_raw = "fabric".into(),
                            "net.minecraftforge" => loader_raw = "forge".into(),
                            "net.neoforged" => loader_raw = "neoforge".into(),
                            "org.quiltmc.quilt-loader" => loader_raw = "quilt".into(),
                            _ => {}
                        }
                    }
                }
            }
        }
        let (loader, raw_loader) = normalize_loader(&loader_raw);
        let game_dir = if dir.join(".minecraft").is_dir() {
            dir.join(".minecraft")
        } else if dir.join("minecraft").is_dir() {
            dir.join("minecraft")
        } else {
            dir
        };
        push_unique(
            out,
            seen,
            launcher,
            launcher_id,
            name,
            version,
            loader,
            raw_loader,
            game_dir,
        );
    }
}

fn scan_atlauncher_dir(root: &Path, out: &mut Vec<ExternalProfile>, seen: &mut HashSet<PathBuf>) {
    let Ok(rd) = fs::read_dir(root) else { return };
    for e in rd.flatten() {
        let dir = e.path();
        if !dir.is_dir() {
            continue;
        }
        let Ok(raw) = fs::read_to_string(dir.join("instance.json")) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let name = v
            .pointer("/launcher/name")
            .and_then(|x| x.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| e.file_name().to_string_lossy().to_string());
        let version = v
            .get("id")
            .and_then(|x| x.as_str())
            .filter(|s| is_valid_version(s))
            .unwrap_or("")
            .to_string();
        let loader_str = v
            .pointer("/launcher/loaderVersion/type")
            .and_then(|x| x.as_str())
            .unwrap_or("vanilla");
        let (loader, raw_loader) = normalize_loader(loader_str);
        push_unique(
            out,
            seen,
            "ATLauncher",
            "atlauncher",
            name,
            version,
            loader,
            raw_loader,
            dir,
        );
    }
}

fn scan_official_mc(mc_dir: &Path, out: &mut Vec<ExternalProfile>, seen: &mut HashSet<PathBuf>) {
    let prof_file = mc_dir.join("launcher_profiles.json");
    let Ok(raw) = fs::read_to_string(&prof_file) else {
        return;
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return;
    };
    let Some(map) = v.get("profiles").and_then(|x| x.as_object()) else {
        return;
    };
    for (key, item) in map {
        let ptype = item.get("type").and_then(|x| x.as_str()).unwrap_or("");
        let custom_dir = item
            .get("gameDir")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        if ptype == "latest-snapshot" && custom_dir.is_none() {
            continue;
        }
        let game_dir = match custom_dir {
            Some(ref d) if d.is_dir() => d.clone(),
            Some(_) => continue,
            None => mc_dir.to_path_buf(),
        };
        if ptype == "latest-release" && custom_dir.is_none() {
            let (mc, wc) = count_dir_items(&game_dir);
            if mc == 0 && wc == 0 {
                continue;
            }
        }
        let name = item
            .get("name")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                if ptype == "latest-release" {
                    "Minecraft (Default)".into()
                } else {
                    key.clone()
                }
            });
        let last_ver = item
            .get("lastVersionId")
            .and_then(|x| x.as_str())
            .unwrap_or("");
        let (version, loader, raw_loader) = parse_official_version_id(last_ver);
        push_unique(
            out,
            seen,
            "Minecraft Launcher",
            "official",
            name,
            version,
            loader,
            raw_loader,
            game_dir,
        );
    }
}

fn scan_launchers_sync() -> Vec<ExternalProfile> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    if let Some(appdata) = env_path("APPDATA") {
        scan_modrinth_root(&appdata.join("ModrinthApp"), &mut out, &mut seen);
        scan_modrinth_root(&appdata.join("com.modrinth.theseus"), &mut out, &mut seen);
        scan_mmc_dir(
            &appdata.join("PrismLauncher").join("instances"),
            "Prism Launcher",
            "prism",
            &mut out,
            &mut seen,
        );
        scan_mmc_dir(
            &appdata.join("MultiMC").join("instances"),
            "MultiMC",
            "multimc",
            &mut out,
            &mut seen,
        );
        scan_atlauncher_dir(&appdata.join("ATLauncher").join("instances"), &mut out, &mut seen);
        scan_official_mc(&appdata.join(".minecraft"), &mut out, &mut seen);
    }
    if let Some(local) = env_path("LOCALAPPDATA") {
        scan_mmc_dir(
            &local.join("MultiMC").join("instances"),
            "MultiMC",
            "multimc",
            &mut out,
            &mut seen,
        );
    }
    if let Some(home) = env_path("USERPROFILE").or_else(|| env_path("HOME")) {
        scan_curseforge_dir(
            &home.join("curseforge").join("minecraft").join("Instances"),
            &mut out,
            &mut seen,
        );
        // Linux/macOS yedek konumlari
        #[cfg(not(target_os = "windows"))]
        {
            scan_modrinth_root(
                &home.join(".local/share/ModrinthApp"),
                &mut out,
                &mut seen,
            );
            scan_mmc_dir(
                &home.join(".local/share/PrismLauncher/instances"),
                "Prism Launcher",
                "prism",
                &mut out,
                &mut seen,
            );
            scan_official_mc(&home.join(".minecraft"), &mut out, &mut seen);
        }
    }

    out.sort_by(|a, b| {
        a.launcher
            .cmp(&b.launcher)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

#[tauri::command]
pub async fn scan_launchers() -> Result<Vec<ExternalProfile>, String> {
    tokio::task::spawn_blocking(scan_launchers_sync)
        .await
        .map_err(|e| format!("tarama hatasi: {e}"))
}

/// Sembolik baglantilari atlayarak klasoru guvenle kopyalar.
fn copy_tree_no_symlinks(src: &Path, dest: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(src).map_err(|e| format!("okunamadi: {e}"))?;
    if meta.file_type().is_symlink() {
        return Ok(());
    }
    fs::create_dir_all(dest).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
    for entry in fs::read_dir(src).map_err(|e| format!("klasor okunamadi: {e}"))? {
        let entry = entry.map_err(|e| format!("klasor okunamadi: {e}"))?;
        let s = entry.path();
        let d = dest.join(entry.file_name());
        let Ok(em) = fs::symlink_metadata(&s) else {
            continue;
        };
        if em.file_type().is_symlink() {
            continue;
        }
        if em.is_dir() {
            copy_tree_no_symlinks(&s, &d)?;
        } else if em.is_file() {
            fs::copy(&s, &d).map_err(|e| format!("kopyalanamadi: {e}"))?;
        }
    }
    Ok(())
}

/// Yalnizca izinli Minecraft kullanici icerigini kopyalar (libraries/versions/logs haric).
fn copy_instance_content(src: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
    for sub in CONTENT_DIRS {
        let s = src.join(sub);
        if s.is_dir() {
            copy_tree_no_symlinks(&s, &dest.join(sub))?;
        }
    }
    for file in CONTENT_FILES {
        let s = src.join(file);
        if let Ok(m) = fs::symlink_metadata(&s) {
            if m.is_file() && !m.file_type().is_symlink() {
                fs::copy(&s, dest.join(file)).map_err(|e| format!("kopyalanamadi: {e}"))?;
            }
        }
    }
    Ok(())
}

fn unique_profile_name(raw: &str, existing: &[Profile]) -> String {
    let base: String = raw.trim().chars().take(32).collect();
    let base = if base.is_empty() {
        "Imported".to_string()
    } else {
        base
    };
    if !existing.iter().any(|p| p.name.eq_ignore_ascii_case(&base)) {
        return base;
    }
    let mut n = 2usize;
    loop {
        let extra = format!(" ({n})");
        let keep = 32usize.saturating_sub(extra.chars().count());
        let trimmed: String = base.chars().take(keep).collect();
        let cand = format!("{trimmed}{extra}");
        if !existing.iter().any(|p| p.name.eq_ignore_ascii_case(&cand)) {
            return cand;
        }
        n += 1;
    }
}

#[tauri::command]
pub async fn import_launcher_profile(
    app: tauri::AppHandle,
    req: ImportProfileReq,
) -> Result<Profile, String> {
    tokio::task::spawn_blocking(move || {
        let req_canon = fs::canonicalize(&req.game_dir)
            .map_err(|_| "kaynak profil klasoru bulunamadi".to_string())?;
        if !req_canon.is_dir() {
            return Err("kaynak bir klasor degil".into());
        }
        // Guvenlik: yalnizca tarayicinin gercekte buldugu launcher klasorleri aktarilabilir
        let scanned = scan_launchers_sync();
        let allowed = scanned.iter().any(|p| {
            fs::canonicalize(&p.game_dir)
                .map(|c| c == req_canon)
                .unwrap_or(false)
        });
        if !allowed {
            return Err("kaynak klasor bilinen bir launcher profili degil".into());
        }

        let version = if is_valid_version(req.version.trim()) {
            req.version.trim().to_string()
        } else if let Some(fb) = req
            .fallback_version
            .as_deref()
            .map(str::trim)
            .filter(|v| is_valid_version(v))
        {
            fb.to_string()
        } else {
            "1.21.4".to_string()
        };
        let (loader, _) = normalize_loader(&req.loader);

        let mut profiles = read_profiles(&app)?;
        let name = unique_profile_name(&req.name, &profiles);
        let profile = Profile {
            id: uuid_simple(),
            name,
            version,
            loader,
            created_at: chrono_now(),
            loader_version: None,
            server: None,
            last_played: None,
            play_minutes: 0,
        };

        let dest_dir = crate::instance::instance_dir(&app, &profile.id)?;
        if let Err(e) = copy_instance_content(&req_canon, &dest_dir) {
            let _ = fs::remove_dir_all(&dest_dir);
            return Err(e);
        }

        profiles.push(profile.clone());
        write_profiles(&app, &profiles)?;
        Ok(profile)
    })
    .await
    .map_err(|e| format!("aktarim hatasi: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_official_ids() {
        assert_eq!(
            parse_official_version_id("fabric-loader-0.16.10-1.21.4"),
            ("1.21.4".into(), "fabric".into(), "fabric".into())
        );
        assert_eq!(
            parse_official_version_id("1.20.1-forge-47.2.0"),
            ("1.20.1".into(), "forge".into(), "forge".into())
        );
        assert_eq!(
            parse_official_version_id("neoforge-21.1.77"),
            ("1.21.1".into(), "vanilla".into(), "neoforge".into())
        );
        assert_eq!(
            parse_official_version_id("1.21.4"),
            ("1.21.4".into(), "vanilla".into(), "vanilla".into())
        );
        assert_eq!(
            parse_official_version_id("latest-release"),
            ("".into(), "vanilla".into(), "vanilla".into())
        );
    }

    #[test]
    fn loader_normalization() {
        assert_eq!(normalize_loader("Fabric"), ("fabric".into(), "fabric".into()));
        assert_eq!(normalize_loader("forge-47.2.0"), ("forge".into(), "forge".into()));
        assert_eq!(normalize_loader("neoforge-21.1"), ("vanilla".into(), "neoforge".into()));
        assert_eq!(normalize_loader("quilt"), ("vanilla".into(), "quilt".into()));
        assert_eq!(normalize_loader(""), ("vanilla".into(), "vanilla".into()));
    }

    #[test]
    fn copies_only_allowed_content() {
        let base = std::env::temp_dir().join(format!("fanet-test-import-{}", uuid_simple()));
        let src = base.join("src");
        let dst = base.join("dst");
        fs::create_dir_all(src.join("mods")).unwrap();
        fs::create_dir_all(src.join("saves/world1")).unwrap();
        fs::create_dir_all(src.join("libraries/big")).unwrap();
        fs::write(src.join("mods/sodium.jar"), b"jar").unwrap();
        fs::write(src.join("saves/world1/level.dat"), b"lvl").unwrap();
        fs::write(src.join("options.txt"), b"fov:1.0").unwrap();
        fs::write(src.join("libraries/big/ignore.jar"), b"no").unwrap();

        copy_instance_content(&src, &dst).unwrap();
        assert!(dst.join("mods/sodium.jar").is_file());
        assert!(dst.join("saves/world1/level.dat").is_file());
        assert!(dst.join("options.txt").is_file());
        assert!(!dst.join("libraries").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn winsqlite3_reads_modrinth_schema() {
        use std::ffi::{c_char, c_int, c_void, CString};
        type OpenV2 =
            unsafe extern "system" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
        type Exec = unsafe extern "system" fn(
            *mut c_void,
            *const c_char,
            *const c_void,
            *mut c_void,
            *mut *mut c_char,
        ) -> c_int;
        type CloseV2 = unsafe extern "system" fn(*mut c_void) -> c_int;
        extern "system" {
            fn LoadLibraryA(name: *const c_char) -> *mut c_void;
            fn GetProcAddress(module: *mut c_void, proc: *const c_char) -> *mut c_void;
            fn FreeLibrary(module: *mut c_void) -> c_int;
        }
        let db_file = std::env::temp_dir().join(format!("fanet-test-mr-{}.db", uuid_simple()));
        let lib = unsafe { LoadLibraryA(b"winsqlite3.dll\0".as_ptr() as *const c_char) };
        assert!(!lib.is_null(), "winsqlite3.dll missing");
        unsafe {
            let open_v2: OpenV2 =
                std::mem::transmute(GetProcAddress(lib, b"sqlite3_open_v2\0".as_ptr() as *const c_char));
            let exec: Exec =
                std::mem::transmute(GetProcAddress(lib, b"sqlite3_exec\0".as_ptr() as *const c_char));
            let close_v2: CloseV2 =
                std::mem::transmute(GetProcAddress(lib, b"sqlite3_close_v2\0".as_ptr() as *const c_char));
            let mut db: *mut c_void = std::ptr::null_mut();
            let cpath = CString::new(db_file.to_string_lossy().as_ref()).unwrap();
            assert_eq!(open_v2(cpath.as_ptr(), &mut db, 6, std::ptr::null()), 0);
            let sql = CString::new(
                "CREATE TABLE profiles (path TEXT, name TEXT, game_version TEXT, mod_loader TEXT);\
                 INSERT INTO profiles VALUES ('TestPack', 'My Fabric Pack', '1.21.4', 'fabric');",
            )
            .unwrap();
            assert_eq!(
                exec(db, sql.as_ptr(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut()),
                0
            );
            close_v2(db);
            FreeLibrary(lib);
        }
        let rows = win_sqlite::read_modrinth_profiles(&db_file);
        let _ = fs::remove_file(&db_file);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].path, "TestPack");
        assert_eq!(rows[0].name, "My Fabric Pack");
        assert_eq!(rows[0].game_version, "1.21.4");
        assert_eq!(rows[0].mod_loader, "fabric");
    }
}
