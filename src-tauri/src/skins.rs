use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

// ---------- Yerel skin kutuphanesi ----------
// Yuklenen PNG'ler skins/ altinda saklanir; aktif olan MS profiline giydirilir.

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkinEntry {
    pub id: String,
    pub variant: String, // classic | slim
    pub active: bool,
    pub added: i64,
}

fn skins_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(crate::minecraft::fanet_root(app)?.join("skins"))
}

fn skins_meta(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(skins_dir(app)?.join("skins.json"))
}

fn now_secs() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn read_skins(app: &tauri::AppHandle) -> Result<Vec<SkinEntry>, String> {
    let file = skins_meta(app)?;
    if !file.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(&file).map_err(|e| format!("okunamadi: {e}"))?;
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(&raw).map_err(|e| format!("json bozuk: {e}"))
}

fn write_skins(app: &tauri::AppHandle, skins: &[SkinEntry]) -> Result<(), String> {
    let file = skins_meta(app)?;
    let raw = serde_json::to_string_pretty(skins).map_err(|e| format!("json yazilamadi: {e}"))?;
    let tmp = file.with_extension("json.tmp");
    fs::write(&tmp, raw).map_err(|e| format!("dosya yazilamadi: {e}"))?;
    fs::rename(&tmp, &file).map_err(|e| format!("dosya tasinamadi: {e}"))?;
    Ok(())
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn valid_variant(v: &str) -> Result<String, String> {
    let v = v.trim().to_lowercase();
    if v == "classic" || v == "slim" {
        Ok(v)
    } else {
        Err("gecersiz model (classic/slim)".into())
    }
}

#[tauri::command]
pub fn list_skins(app: tauri::AppHandle) -> Result<Vec<SkinEntry>, String> {
    let mut skins = read_skins(&app)?;
    // Oksuz kayitlari temizle (PNG'si silinmisse)
    let dir = skins_dir(&app)?;
    let before = skins.len();
    skins.retain(|s| dir.join(format!("{}.png", s.id)).exists());
    if skins.len() != before {
        let _ = write_skins(&app, &skins);
    }
    Ok(skins)
}

/// PNG secip kutuphaneye ekler. Yeni giriyi dondurur.
#[tauri::command]
pub async fn add_skin(app: tauri::AppHandle, variant: String) -> Result<SkinEntry, String> {
    let variant = valid_variant(&variant)?;
    let picked = tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .add_filter("Skin (.png)", &["png"])
            .pick_file()
    })
    .await
    .map_err(|e| format!("dosya secme acilamadi: {e}"))?;
    let Some(path) = picked else {
        return Err("iptal".into());
    };
    let bytes = fs::read(&path).map_err(|e| format!("dosya okunamadi: {e}"))?;
    crate::auth::check_png(&bytes)?;
    let dir = skins_dir(&app)?;
    fs::create_dir_all(&dir).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
    let mut skins = read_skins(&app)?;
    let entry = SkinEntry {
        id: uuid::Uuid::new_v4().to_string(),
        variant,
        active: skins.is_empty(),
        added: now_secs(),
    };
    fs::write(dir.join(format!("{}.png", entry.id)), &bytes)
        .map_err(|e| format!("kaydedilemedi: {e}"))?;
    skins.push(entry.clone());
    write_skins(&app, &skins)?;
    Ok(entry)
}

/// Kutphanedeki skini MS profiline giydirir ve aktif isaretler.
#[tauri::command]
pub async fn wear_skin(app: tauri::AppHandle, id: String) -> Result<(), String> {
    if !valid_id(&id) {
        return Err("gecersiz skin".into());
    }
    let mut skins = read_skins(&app)?;
    let pos = skins.iter().position(|s| s.id == id);
    let Some(i) = pos else {
        return Err("skin bulunamadi".into());
    };
    let bytes = fs::read(skins_dir(&app)?.join(format!("{id}.png")))
        .map_err(|e| format!("dosya okunamadi: {e}"))?;
    let sess = crate::auth::ensure_fresh_session(&app)
        .await
        .ok_or("once Microsoft girisi yapin")?;
    crate::auth::push_skin_bytes(&sess.mc_token, bytes, &skins[i].variant).await?;
    for s in skins.iter_mut() {
        s.active = s.id == id;
    }
    write_skins(&app, &skins)?;
    Ok(())
}

/// Kutphaneden siler (MS profilindeki giyili skine dokunmaz).
#[tauri::command]
pub fn delete_skin(app: tauri::AppHandle, id: String) -> Result<(), String> {
    if !valid_id(&id) {
        return Err("gecersiz skin".into());
    }
    let mut skins = read_skins(&app)?;
    let before = skins.len();
    skins.retain(|s| s.id != id);
    if skins.len() == before {
        return Err("skin bulunamadi".into());
    }
    let _ = fs::remove_file(skins_dir(&app)?.join(format!("{id}.png")));
    write_skins(&app, &skins)?;
    Ok(())
}

/// Skini giyilebilen dosyayla degistirir (edit modalindaki Replace).
#[tauri::command]
pub async fn replace_skin(app: tauri::AppHandle, id: String) -> Result<SkinEntry, String> {
    if !valid_id(&id) {
        return Err("gecersiz skin".into());
    }
    let picked = tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .add_filter("Skin (.png)", &["png"])
            .pick_file()
    })
    .await
    .map_err(|e| format!("dosya secme acilamadi: {e}"))?;
    let Some(path) = picked else {
        return Err("iptal".into());
    };
    let bytes = fs::read(&path).map_err(|e| format!("dosya okunamadi: {e}"))?;
    crate::auth::check_png(&bytes)?;
    let skins = read_skins(&app)?;
    let pos = skins.iter().position(|s| s.id == id);
    let Some(i) = pos else {
        return Err("skin bulunamadi".into());
    };
    fs::write(skins_dir(&app)?.join(format!("{id}.png")), &bytes)
        .map_err(|e| format!("kaydedilemedi: {e}"))?;
    // Aktifse hemen giydir (gorunum guncellensin)
    if skins[i].active {
        let sess = crate::auth::ensure_fresh_session(&app)
            .await
            .ok_or("once Microsoft girisi yapin")?;
        crate::auth::push_skin_bytes(&sess.mc_token, bytes, &skins[i].variant).await?;
    }
    Ok(skins[i].clone())
}

/// Kol modelini degistirir (edit modalindaki Wide/Slim).
#[tauri::command]
pub fn set_skin_variant(
    app: tauri::AppHandle,
    id: String,
    variant: String,
) -> Result<SkinEntry, String> {
    if !valid_id(&id) {
        return Err("gecersiz skin".into());
    }
    let variant = valid_variant(&variant)?;
    let mut skins = read_skins(&app)?;
    let pos = skins.iter().position(|s| s.id == id);
    let Some(i) = pos else {
        return Err("skin bulunamadi".into());
    };
    skins[i].variant = variant;
    write_skins(&app, &skins)?;
    Ok(skins[i].clone())
}

/// Goruntuleme icin data URL (CORS sorunsuz 3D doku yukleme).
#[tauri::command]
pub fn skin_image(app: tauri::AppHandle, id: String) -> Result<String, String> {
    if !valid_id(&id) {
        return Err("gecersiz skin".into());
    }
    let p = skins_dir(&app)?.join(format!("{id}.png"));
    let bytes = fs::read(&p).map_err(|_| "skin bulunamadi".to_string())?;
    use base64::Engine as _;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    ))
}
