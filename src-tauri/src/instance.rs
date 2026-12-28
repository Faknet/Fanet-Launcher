use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::minecraft::fanet_root;

// ---------- Instance dosya islemleri (detay ekrani icin) ----------

fn is_valid_id(id: &str) -> bool {
    if id.len() < 1 || id.len() > 64 {
        return false;
    }
    if id.contains("..") || id.contains('/') || id.contains('\\') {
        return false;
    }
    id.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub(crate) fn instance_dir(app: &tauri::AppHandle, profile_id: &str) -> Result<PathBuf, String> {
    if !is_valid_id(profile_id) {
        return Err("gecersiz profil".into());
    }
    Ok(fanet_root(app)?.join("instances").join(profile_id))
}

fn is_valid_mod_file(name: &str) -> bool {
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return false;
    }
    name.ends_with(".jar") || name.ends_with(".jar.disabled")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModEntry {
    pub file: String,
    pub name: String,
    pub enabled: bool,
    pub size: u64,
    /// Cikarilmis mod ikonunun yerel yolu (yoksa harf gosterilir).
    #[serde(default)]
    pub icon: Option<String>,
    /// Modrinth eslesmesinden gelen uzak ikon (yerel yoksa kullanilir).
    #[serde(default)]
    pub icon_url: Option<String>,
}

/// Jar icindeki mod bilgisini oku: (gorunen ad, ikonun zip yolu).
fn read_mod_meta(jar: &std::path::Path) -> (Option<String>, Option<String>) {
    use std::io::Read as _;
    let file = match fs::File::open(jar) {
        Ok(f) => f,
        Err(_) => return (None, None),
    };
    let mut zip = match zip::ZipArchive::new(file) {
        Ok(z) => z,
        Err(_) => return (None, None),
    };
    // Fabric
    if let Ok(mut e) = zip.by_name("fabric.mod.json") {
        let mut raw = String::new();
        if e.read_to_string(&mut raw).is_ok() {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                let name = v
                    .get("name")
                    .and_then(|n| n.as_str())
                    .map(str::to_string);
                let icon = match v.get("icon") {
                    Some(serde_json::Value::String(s)) => Some(s.clone()),
                    Some(serde_json::Value::Object(o)) => o
                        .values()
                        .find_map(|x| x.as_str().map(str::to_string)),
                    _ => None,
                };
                if name.is_some() || icon.is_some() {
                    return (name, icon);
                }
            }
        }
    }
    // Forge / NeoForge (1.13+)
    for toml_path in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Ok(mut e) = zip.by_name(toml_path) {
            let mut raw = String::new();
            if e.read_to_string(&mut raw).is_ok() {
                let name = toml_value(&raw, "displayName");
                let icon = toml_value(&raw, "logoFile");
                if name.is_some() || icon.is_some() {
                    return (name, icon);
                }
            }
        }
    }
    // Eski Forge
    if let Ok(mut e) = zip.by_name("mcmod.info") {
        let mut raw = String::new();
        if e.read_to_string(&mut raw).is_ok() {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                let arr = if let Some(a) = v.as_array() {
                    a.clone()
                } else {
                    v.get("modList")
                        .and_then(|a| a.as_array())
                        .cloned()
                        .unwrap_or_default()
                };
                if let Some(first) = arr.first() {
                    let name = first
                        .get("name")
                        .and_then(|n| n.as_str())
                        .map(str::to_string);
                    if name.is_some() {
                        return (name, None);
                    }
                }
            }
        }
    }
    (None, None)
}

/// Mini TOML: anahtar="deger" satirini bulur (displayName/logoFile icin yeterli).
fn toml_value(raw: &str, key: &str) -> Option<String> {
    for line in raw.lines() {
        let rest = line.trim().strip_prefix(key)?.trim_start();
        let rest = rest.strip_prefix('=')?.trim_start();
        if rest.starts_with('"') {
            return rest[1..].split('"').next().map(str::to_string);
        }
    }
    None
}

/// Mod ikonunu cache'e cikarir ve data URI olarak dondurur (assetProtocol gerektirmez).
fn mod_icon_data_uri(
    app: &tauri::AppHandle,
    jar: &std::path::Path,
    zip_path: &str,
) -> Option<String> {
    use base64::Engine as _;
    let zp = zip_path.trim().trim_start_matches('/');
    let ext = std::path::Path::new(zp)
        .extension()?
        .to_string_lossy()
        .to_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        _ => return None,
    };
    // zip-slip: zip ici yol Normal bilesenlerden olusmali
    if std::path::Path::new(zp).components().any(|c| {
        !matches!(c, std::path::Component::Normal(_))
    }) {
        return None;
    }
    let stem = jar.file_stem()?.to_string_lossy().to_string();
    let size = fs::metadata(jar).map(|m| m.len()).unwrap_or(0);
    let dir = fanet_root(app).ok()?.join("cache").join("modicons");
    let dest = dir.join(format!("{stem}-{size}.{ext}"));
    if !dest.exists() {
        let file = fs::File::open(jar).ok()?;
        let mut zip = zip::ZipArchive::new(file).ok()?;
        let mut e = zip.by_name(zp).ok()?;
        fs::create_dir_all(&dir).ok()?;
        let mut out = fs::File::create(&dest).ok()?;
        std::io::copy(&mut e, &mut out).ok()?;
    }
    let bytes = fs::read(&dest).ok()?;
    if bytes.is_empty() || bytes.len() > 512 * 1024 {
        return None;
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:{mime};base64,{b64}"))
}

/// sha512 ile Modrinth projesinin ikonunu bulur.
async fn modrinth_icon_url(sha512: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct VerResp {
        #[serde(default)]
        project_id: Option<String>,
    }
    #[derive(serde::Deserialize)]
    struct ProjResp {
        #[serde(default)]
        icon_url: Option<String>,
    }
    let v: VerResp = crate::minecraft::http()
        .get(format!(
            "https://api.modrinth.com/v2/version_file/{sha512}?algorithm=sha512"
        ))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;
    let pid = v.project_id.filter(|s| !s.is_empty())?;
    let p: ProjResp = crate::minecraft::http()
        .get(format!("https://api.modrinth.com/v2/project/{pid}"))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;
    p.icon_url.filter(|u| !u.is_empty())
}

/// mods/ klasorundeki jar'lari listeler (.jar.disabled = kapali).
#[tauri::command]
pub async fn list_instance_mods(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<Vec<ModEntry>, String> {
    let dir = instance_dir(&app, &profile_id)?.join("mods");
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let entries = fs::read_dir(&dir).map_err(|e| format!("mods okunamadi: {e}"))?;
    for e in entries.flatten() {
        let file = e.file_name().to_string_lossy().to_string();
        if !is_valid_mod_file(&file) {
            continue;
        }
        let enabled = file.ends_with(".jar");
        let stem = file
            .strip_suffix(".disabled")
            .unwrap_or(&file)
            .strip_suffix(".jar")
            .unwrap_or(&file)
            .to_string();
        let size = e.metadata().map(|m| m.len()).unwrap_or(0);
        let jar_path = dir.join(&file);
        let (meta_name, meta_icon) = read_mod_meta(&jar_path);
        let name = meta_name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(stem);
        let icon = meta_icon.and_then(|zp| mod_icon_data_uri(&app, &jar_path, &zp));
        let icon_url = if icon.is_none() {
            match crate::minecraft::sha512_of(&jar_path) {
                Some(h) => modrinth_icon_url(&h).await,
                None => None,
            }
        } else {
            None
        };
        out.push(ModEntry {
            file,
            name,
            enabled,
            size,
            icon,
            icon_url,
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

/// Modu acar/kapatir (yeniden adlandirma ile).
#[tauri::command]
pub fn set_mod_enabled(
    app: tauri::AppHandle,
    profile_id: String,
    file: String,
    enabled: bool,
) -> Result<(), String> {
    if !is_valid_mod_file(&file) {
        return Err("gecersiz dosya adi".into());
    }
    let dir = instance_dir(&app, &profile_id)?.join("mods");
    let src = dir.join(&file);
    if !src.exists() {
        return Err("dosya bulunamadi".into());
    }
    let base = file
        .strip_suffix(".disabled")
        .unwrap_or(&file)
        .strip_suffix(".jar")
        .unwrap_or(&file);
    let target_name = if enabled {
        format!("{base}.jar")
    } else {
        format!("{base}.jar.disabled")
    };
    if target_name == file {
        return Ok(());
    }
    fs::rename(&src, dir.join(&target_name)).map_err(|e| format!("yeniden adlandirilamadi: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn delete_mod(app: tauri::AppHandle, profile_id: String, file: String) -> Result<(), String> {
    if !is_valid_mod_file(&file) {
        return Err("gecersiz dosya adi".into());
    }
    let path = instance_dir(&app, &profile_id)?.join("mods").join(&file);
    if !path.exists() {
        return Err("dosya bulunamadi".into());
    }
    fs::remove_file(&path).map_err(|e| format!("silinemedi: {e}"))?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

const ALLOWED_SUBS: &[&str] = &[
    "",
    "mods",
    "saves",
    "logs",
    "resourcepacks",
    "shaderpacks",
    "screenshots",
    "config",
];

/// Instance alt klasorlerini listeler (Files/Worlds/Logs sekmeleri icin).
#[tauri::command]
pub fn list_instance_dir(
    app: tauri::AppHandle,
    profile_id: String,
    sub: String,
) -> Result<Vec<DirEntry>, String> {
    if !ALLOWED_SUBS.contains(&sub.as_str()) {
        return Err("gecersiz klasor".into());
    }
    let mut dir = instance_dir(&app, &profile_id)?;
    if !sub.is_empty() {
        dir = dir.join(&sub);
    }
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let entries = fs::read_dir(&dir).map_err(|e| format!("klasor okunamadi: {e}"))?;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let meta = e.metadata().ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        out.push(DirEntry {
            name,
            is_dir,
            size: meta.map(|m| m.len()).unwrap_or(0),
        });
    }
    out.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(out)
}

/// Kucuk metin dosyalarini okur (log goruntuleme icin, max 512 KB).
#[tauri::command]
pub fn read_instance_file(
    app: tauri::AppHandle,
    profile_id: String,
    sub: String,
    file: String,
) -> Result<String, String> {
    if !ALLOWED_SUBS.contains(&sub.as_str()) {
        return Err("gecersiz klasor".into());
    }
    if file.contains('/') || file.contains('\\') || file.contains("..") {
        return Err("gecersiz dosya adi".into());
    }
    let low = file.to_lowercase();
    let ok_ext = low.ends_with(".log") || low.ends_with(".txt") || low.ends_with(".json");
    if !ok_ext {
        return Err("bu dosya turu gosterilemez".into());
    }
    let path = instance_dir(&app, &profile_id)?.join(&sub).join(&file);
    let meta = fs::metadata(&path).map_err(|_| "dosya bulunamadi".to_string())?;
    if meta.len() > 512 * 1024 {
        return Err("dosya cok buyuk (512 KB sinir)".into());
    }
    let raw = fs::read(&path).map_err(|e| format!("okunamadi: {e}"))?;
    let text = String::from_utf8_lossy(&raw).to_string();
    // Sondan 400 satir yeter (log kuyrugu)
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(400);
    Ok(lines[start..].join("\n"))
}

// ---------- Dunya yedekleme (saves/ -> zip) ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupEntry {
    pub name: String,
    pub size: u64,
    pub date: i64,
}

fn backups_dir(app: &tauri::AppHandle, profile_id: &str) -> Result<PathBuf, String> {
    // gecersiz id'yi instance_dir ile ele
    instance_dir(app, profile_id)?;
    Ok(fanet_root(app)?.join("backups").join(profile_id))
}

/// Klasoru zip'e ogut (ic ice; zip yollari saves/'e gore bagil).
fn add_dir_to_zip(
    w: &mut zip::ZipWriter<fs::File>,
    dir: &std::path::Path,
    base: &std::path::Path,
) -> Result<(), String> {
    let opts: zip::write::SimpleFileOptions = Default::default();
    for e in fs::read_dir(dir).map_err(|e| format!("klasor okunamadi: {e}"))? {
        let e = e.map_err(|e| format!("klasor okunamadi: {e}"))?;
        let p = e.path();
        let rel = p
            .strip_prefix(base)
            .unwrap_or(&p)
            .to_string_lossy()
            .replace('\\', "/");
        if p.is_dir() {
            w.add_directory(format!("{rel}/"), opts)
                .map_err(|e| format!("zip yazilamadi: {e}"))?;
            add_dir_to_zip(w, &p, base)?;
        } else {
            w.start_file(rel, opts)
                .map_err(|e| format!("zip yazilamadi: {e}"))?;
            let mut f = fs::File::open(&p).map_err(|e| format!("okunamadi: {e}"))?;
            std::io::copy(&mut f, w).map_err(|e| format!("zip yazilamadi: {e}"))?;
        }
    }
    Ok(())
}

/// saves/ klasorunu zaman damgali zip'e yedekler. Dosya adini dondurur.
#[tauri::command]
pub fn backup_worlds(app: tauri::AppHandle, profile_id: String) -> Result<String, String> {
    let saves = instance_dir(&app, &profile_id)?.join("saves");
    if !saves.exists() {
        return Err("yedeklenecek dunya yok (saves klasoru bulunamadi)".into());
    }
    let dir = backups_dir(&app, &profile_id)?;
    fs::create_dir_all(&dir).map_err(|e| format!("yedek klasoru olusturulamadi: {e}"))?;
    let name = format!("worlds-{}.zip", chrono_now());
    let file = fs::File::create(dir.join(&name)).map_err(|e| format!("zip olusturulamadi: {e}"))?;
    let mut w = zip::ZipWriter::new(file);
    add_dir_to_zip(&mut w, &saves, &saves)?;
    w.finish().map_err(|e| format!("zip kapatilamadi: {e}"))?;
    Ok(name)
}

// ---------- Tek dunya islemleri ----------

fn valid_world_name(name: &str) -> Result<String, String> {
    let n = name.trim().to_string();
    if n.is_empty() || n.chars().count() > 64 {
        return Err("dunya adi 1-64 karakter olmali".into());
    }
    if n.contains('/') || n.contains('\\') || n.contains("..") {
        return Err("gecersiz dunya adi".into());
    }
    // "." saves'in kendisi olur; Windows rezerve adlari + nokta/boşluk bitisi sorun cikarir.
    let up = n.to_uppercase();
    if n == "."
        || n.ends_with('.')
        || n.ends_with(' ')
        || [
            "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6",
            "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6",
            "LPT7", "LPT8", "LPT9",
        ]
        .contains(&up.as_str())
    {
        return Err("gecersiz dunya adi".into());
    }
    Ok(n)
}

fn world_dir(app: &tauri::AppHandle, profile_id: &str, name: &str) -> Result<PathBuf, String> {
    let n = valid_world_name(name)?;
    Ok(instance_dir(app, profile_id)?.join("saves").join(&n))
}

/// Yeni bos dunya klasoru olusturur.
#[tauri::command]
pub fn create_world(app: tauri::AppHandle, profile_id: String, name: String) -> Result<(), String> {
    let dir = world_dir(&app, &profile_id, &name)?;
    if dir.exists() {
        return Err("bu isimde dunya zaten var".into());
    }
    fs::create_dir_all(&dir).map_err(|e| format!("dunya olusturulamadi: {e}"))?;
    Ok(())
}

/// Dunyayi siler (geri alinamaz).
#[tauri::command]
pub fn delete_world(app: tauri::AppHandle, profile_id: String, name: String) -> Result<(), String> {
    let dir = world_dir(&app, &profile_id, &name)?;
    if !dir.is_dir() {
        return Err("dunya bulunamadi".into());
    }
    fs::remove_dir_all(&dir).map_err(|e| format!("dunya silinemedi: {e}"))?;
    Ok(())
}

/// Dunyayi yeniden adlandirir.
#[tauri::command]
pub fn rename_world(
    app: tauri::AppHandle,
    profile_id: String,
    old: String,
    new: String,
) -> Result<(), String> {
    let src = world_dir(&app, &profile_id, &old)?;
    let dest = world_dir(&app, &profile_id, &new)?;
    if !src.is_dir() {
        return Err("dunya bulunamadi".into());
    }
    if dest.exists() {
        return Err("bu isimde dunya zaten var".into());
    }
    fs::rename(&src, &dest).map_err(|e| format!("yeniden adlandirilamadi: {e}"))?;
    Ok(())
}

/// Tek dunyayi yedekler (backups/ altina). Dosya adini dondurur.
#[tauri::command]
pub fn backup_world(
    app: tauri::AppHandle,
    profile_id: String,
    name: String,
) -> Result<String, String> {
    let src = world_dir(&app, &profile_id, &name)?;
    if !src.is_dir() {
        return Err("dunya bulunamadi".into());
    }
    let dir = backups_dir(&app, &profile_id)?;
    fs::create_dir_all(&dir).map_err(|e| format!("yedek klasoru olusturulamadi: {e}"))?;
    let safe: String = name
        .trim()
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let fname = format!("world-{safe}-{}.zip", chrono_now());
    let file = fs::File::create(dir.join(&fname)).map_err(|e| format!("zip olusturulamadi: {e}"))?;
    let mut w = zip::ZipWriter::new(file);
    add_dir_to_zip(&mut w, &src, &src)?;
    w.finish().map_err(|e| format!("zip kapatilamadi: {e}"))?;
    Ok(fname)
}

/// Tek dunyayi zip olarak disa aktarir. Kaydedilen dosya adini dondurur.
#[tauri::command]
pub async fn export_world(
    app: tauri::AppHandle,
    profile_id: String,
    name: String,
) -> Result<String, String> {
    let src = world_dir(&app, &profile_id, &name)?;
    if !src.is_dir() {
        return Err("dunya bulunamadi".into());
    }
    let default_name = format!("{name}.zip");
    let dest = tokio::task::spawn_blocking(move || {
        rfd::FileDialog::new()
            .add_filter("Zip arsivi (.zip)", &["zip"])
            .set_file_name(&default_name)
            .save_file()
    })
    .await
    .map_err(|e| format!("kaydet penceresi acilamadi: {e}"))?;
    let Some(mut dest) = dest else {
        return Err("iptal".into());
    };
    if dest.extension().is_none() {
        dest.set_extension("zip");
    }
    let file = fs::File::create(&dest).map_err(|e| format!("dosya olusturulamadi: {e}"))?;
    let mut w = zip::ZipWriter::new(file);
    add_dir_to_zip(&mut w, &src, &src)?;
    w.finish().map_err(|e| format!("zip kapatilamadi: {e}"))?;
    Ok(dest
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldInfo {
    pub size: u64,
    pub files: u64,
}

fn dir_stats(dir: &std::path::Path, size: &mut u64, files: &mut u64) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            dir_stats(&p, size, files);
        } else {
            *files += 1;
            *size += e.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
}

/// Dunya bilgisi (hover ipucu icin): toplam boyut + dosya sayisi.
#[tauri::command]
pub fn world_info(
    app: tauri::AppHandle,
    profile_id: String,
    name: String,
) -> Result<WorldInfo, String> {
    let dir = world_dir(&app, &profile_id, &name)?;
    if !dir.is_dir() {
        return Err("dunya bulunamadi".into());
    }
    let (mut size, mut files) = (0u64, 0u64);
    dir_stats(&dir, &mut size, &mut files);
    Ok(WorldInfo { size, files })
}

/// Ornegi mevcut yedeklerini listeler (yeni once).
#[tauri::command]
pub fn list_backups(app: tauri::AppHandle, profile_id: String) -> Result<Vec<BackupEntry>, String> {
    let dir = backups_dir(&app, &profile_id)?;
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(&dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.ends_with(".zip") {
                continue;
            }
            let Ok(meta) = e.metadata() else { continue };
            let date = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            out.push(BackupEntry {
                name,
                size: meta.len(),
                date,
            });
        }
    }
    out.sort_by(|a, b| b.date.cmp(&a.date));
    Ok(out)
}

/// Yedegi saves/ klasorune geri yukler (ustune yazar — arayuz onay sorar).
#[tauri::command]
pub fn restore_backup(app: tauri::AppHandle, profile_id: String, name: String) -> Result<(), String> {
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err("gecersiz yedek adi".into());
    }
    let saves = instance_dir(&app, &profile_id)?.join("saves");
    let path = backups_dir(&app, &profile_id)?.join(&name);
    let file = fs::File::open(&path).map_err(|_| "yedek bulunamadi".to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| "yedek bozuk".to_string())?;
    fs::create_dir_all(&saves).map_err(|e| format!("saves olusturulamadi: {e}"))?;
    let mut left = crate::minecraft::UNZIP_CAP_BYTES;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| format!("yedek okunamadi: {e}"))?;
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = entry.enclosed_name() else { continue };
        let dest = saves.join(rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
        }
        let mut out = fs::File::create(&dest).map_err(|e| format!("yazilamadi: {e}"))?;
        crate::minecraft::copy_capped(&mut entry, &mut out, &mut left)
            .map_err(|e| format!("kopyalanamadi: {e}"))?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShotEntry {
    pub profile_id: String,
    pub profile: String,
    pub name: String,
    pub date: i64,
    pub size: u64,
}

/// Tum profillerin ekran goruntuleri (yeniden eskiye).
#[tauri::command]
pub fn list_all_screenshots(app: tauri::AppHandle) -> Result<Vec<ShotEntry>, String> {
    let profiles = crate::read_profiles(&app)?;
    let mut out = Vec::new();
    for p in &profiles {
        let dir = instance_dir(&app, &p.id)?.join("screenshots");
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let low = name.to_lowercase();
            if !(low.ends_with(".png") || low.ends_with(".jpg") || low.ends_with(".jpeg")) {
                continue;
            }
            let Ok(meta) = e.metadata() else { continue };
            if !meta.is_file() {
                continue;
            }
            let date = meta
                .modified()
                .ok()
                .and_then(|t| {
                    t.duration_since(std::time::UNIX_EPOCH)
                        .ok()
                        .map(|d| d.as_secs() as i64)
                })
                .unwrap_or(0);
            out.push(ShotEntry {
                profile_id: p.id.clone(),
                profile: p.name.clone(),
                name,
                date,
                size: meta.len(),
            });
        }
    }
    out.sort_by(|a, b| b.date.cmp(&a.date));
    Ok(out)
}

fn chrono_now() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn dunya_adlari() {
        assert!(super::valid_world_name("New World").is_ok());
        assert!(super::valid_world_name(".").is_err());
        assert!(super::valid_world_name("..").is_err());
        assert!(super::valid_world_name("CON").is_err());
        assert!(super::valid_world_name("x.").is_err());
        assert!(super::valid_world_name("a/b").is_err());
        assert!(super::valid_world_name(" ").is_err());
    }
}

