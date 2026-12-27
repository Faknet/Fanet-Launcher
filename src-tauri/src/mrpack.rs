use serde::Deserialize;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::instance::instance_dir;
use crate::minecraft::dl_retry;

// ---------- .mrpack (Modrinth mod paketi) ice aktarma ----------
// mrpack = zip icinde modrinth.index.json + overrides/ klasoru.
// Paketi sec, profil olustur, dosyalari indir, overrides'i cikar, yukleyiciyi kur.

#[derive(Deserialize)]
struct MrpackIndex {
    name: String,
    dependencies: std::collections::HashMap<String, String>,
    #[serde(default)]
    files: Vec<MrpackFile>,
}
#[derive(Deserialize)]
struct MrpackFile {
    path: String,
    #[serde(default)]
    env: Option<MrEnv>,
    #[serde(default)]
    downloads: Vec<String>,
}
#[derive(Deserialize)]
struct MrEnv {
    #[serde(default)]
    client: Option<String>,
}

/// Zip/paketteki bagil yolu dogrula (zip-slip onlemi: .. ve kok yasak).
fn safe_rel(raw: &str) -> Result<PathBuf, String> {
    let p = Path::new(raw);
    if p
        .components()
        .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err(format!("pakette gecersiz yol: {raw}"));
    }
    Ok(p.to_path_buf())
}

fn now_secs() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[tauri::command]
pub async fn import_mrpack(app: tauri::AppHandle) -> Result<crate::Profile, String> {
    use tauri::Emitter as _;

    // 1) Dosya sec (Windows'ta sync rfd her thread'den calisir)
    let picked = tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .add_filter("Modrinth paketi (.mrpack)", &["mrpack"])
            .pick_file()
    })
    .await
    .map_err(|e| format!("dosya secme acilamadi: {e}"))?;
    let Some(path) = picked else {
        return Err("iptal".into());
    };

    // 2) Paketin kendini oku
    let file = fs::File::open(&path).map_err(|e| format!("paket acilamadi: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("paket bozuk zip: {e}"))?;
    let idx: MrpackIndex = {
        let mut raw = String::new();
        zip.by_name("modrinth.index.json")
            .map_err(|_| "modrinth.index.json yok — bu bir Modrinth paketi degil".to_string())?
            .read_to_string(&mut raw)
            .map_err(|e| format!("paket bilgisi okunamadi: {e}"))?;
        serde_json::from_str(&raw).map_err(|e| format!("paket bilgisi bozuk: {e}"))?
    };

    let game = idx
        .dependencies
        .get("minecraft")
        .ok_or("paket Minecraft surumu belirtmiyor")?
        .clone();
    let (loader, loader_dep) = if let Some(v) = idx.dependencies.get("fabric-loader") {
        ("fabric", Some(v.clone()))
    } else if let Some(v) = idx.dependencies.get("forge") {
        ("forge", Some(v.clone()))
    } else if idx.dependencies.contains_key("quilt-loader") {
        return Err("Quilt paketleri henuz desteklenmiyor".into());
    } else {
        ("vanilla", None)
    };

    // 3) Profil olustur (isim cakismasini "Paket (2)" ile coz)
    let mut profiles = crate::read_profiles(&app)?;
    let mut name = idx.name.trim().to_string();
    if name.is_empty() {
        name = "Modrinth paketi".into();
    }
    let base = name.clone();
    let mut n = 2;
    while profiles.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
        name = format!("{base} ({n})");
        n += 1;
    }
    let mut profile = crate::Profile {
        id: uuid::Uuid::new_v4().to_string(),
        name,
        version: game.clone(),
        loader: loader.into(),
        created_at: now_secs(),
        loader_version: None,
        server: None,
        last_played: None,
        play_minutes: 0,
    };
    let inst = instance_dir(&app, &profile.id)?;
    fs::create_dir_all(&inst).map_err(|e| format!("ornek klasoru olusturulamadi: {e}"))?;

    // 4) overrides/ klasorunu cikar (config, shaderpacks vb. dosyalar)
    let mut left = crate::minecraft::UNZIP_CAP_BYTES;
    for i in 0..zip.len() {
        let entry_name = zip
            .by_index(i)
            .map_err(|e| format!("paket okunamadi: {e}"))?
            .enclosed_name()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        if !entry_name.starts_with("overrides/") || entry_name.ends_with('/') {
            continue;
        }
        let rel = entry_name.strip_prefix("overrides/").unwrap_or(&entry_name);
        let rel = safe_rel(rel)?;
        let dest = inst.join(&rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
        }
        let mut entry = zip
            .by_name(&entry_name)
            .map_err(|e| format!("paket okunamadi: {e}"))?;
        let mut out = fs::File::create(&dest).map_err(|e| format!("yazilamadi: {e}"))?;
        crate::minecraft::copy_capped(&mut entry, &mut out, &mut left)
            .map_err(|e| format!("kopyalanamadi: {e}"))?;
    }

    // 5) Paket dosyalarini indir (client tarafinda istenmeyenleri atla)
    let total = idx.files.len();
    for (done, f) in idx.files.iter().enumerate() {
        if let Some(env) = &f.env {
            if env.client.as_deref() == Some("unsupported") {
                continue;
            }
        }
        let Some(url) = f.downloads.first() else { continue };
        let rel = safe_rel(&f.path)?;
        let dest = inst.join(&rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
        }
        dl_retry(url, &dest).await?;
        let _ = app.emit("mrpack-progress", (done + 1, total));
    }

    // 6) Yukleyici kur (fabric: paketin loader surumuyle)
    if loader != "vanilla" {
        let id = if loader == "fabric" {
            crate::loader::install_fabric(&app, &game, loader_dep.as_deref()).await?
        } else {
            crate::loader::install_forge(&app, &game, loader_dep.as_deref()).await?
        };
        profile.loader_version = Some(id);
    }

    profiles.push(profile.clone());
    crate::write_profiles(&app, &profiles)?;
    Ok(profile)
}

// ---------- .mrpack disa aktarma (import'un tersi) ----------
// Ornek klasorunu tara: Modrinth'te hash'i bulunan modlar files listesine
// (indirme URL'siyle), bulunamayanlar + diger dosyalar overrides/'a gomulur.

// Pakette olmamasi gereken klasorler (dunya/log/yedek/tmp)
const EXPORT_SKIP: &[&str] = &["saves", "logs", "backups", "crash-reports", "tmp", "cache"];

#[derive(serde::Serialize)]
struct MrpackOutIndex {
    #[serde(rename = "formatVersion")]
    format_version: u8,
    game: String,
    #[serde(rename = "versionId")]
    version_id: String,
    name: String,
    dependencies: std::collections::HashMap<String, String>,
    files: Vec<MrpackOutFile>,
}

#[derive(serde::Serialize)]
struct MrpackOutFile {
    path: String,
    hashes: std::collections::HashMap<String, String>,
    env: std::collections::HashMap<String, String>,
    downloads: Vec<String>,
}

#[derive(serde::Deserialize)]
struct MrVersion {
    files: Vec<MrVersionFile>,
}

#[derive(serde::Deserialize)]
struct MrVersionFile {
    #[serde(default)]
    hashes: std::collections::HashMap<String, String>,
    #[serde(default)]
    url: String,
    #[serde(default)]
    primary: bool,
}

fn to_hex(bytes: &[u8]) -> String {
    const H: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(H[(b >> 4) as usize] as char);
        s.push(H[(b & 15) as usize] as char);
    }
    s
}

fn sha512_file(path: &Path) -> Result<String, String> {
    use sha2::Digest as _;
    use std::io::Read as _;
    let mut f = fs::File::open(path).map_err(|e| format!("okunamadi: {e}"))?;
    let mut h = sha2::Sha512::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("okunamadi: {e}"))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(to_hex(&h.finalize()))
}

fn sha1_file(path: &Path) -> Result<String, String> {
    use sha1::Digest as _;
    use std::io::Read as _;
    let mut f = fs::File::open(path).map_err(|e| format!("okunamadi: {e}"))?;
    let mut h = sha1::Sha1::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("okunamadi: {e}"))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(to_hex(&h.finalize()))
}

/// sha512 hash'inden Modrinth surum dosyasini bulur. Donus: (url, sha1).
async fn modrinth_match(sha512: &str) -> Option<(String, String)> {
    let v: MrVersion = crate::minecraft::http()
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
    let f = v
        .files
        .iter()
        .find(|f| f.hashes.get("sha512").is_some_and(|h| h == sha512))
        .or_else(|| v.files.iter().find(|f| f.primary))
        .or_else(|| v.files.first())?;
    if f.url.is_empty() {
        return None;
    }
    Some((
        f.url.clone(),
        f.hashes.get("sha1").cloned().unwrap_or_default(),
    ))
}

/// Kurulu yukleyici id'sinden mrpack dependency'sini cikarir.
/// fabric: "fabric-loader-0.16.10-1.21.4" -> ("fabric-loader", "0.16.10")
/// forge: "1.20.1-forge-47.2.0" -> ("forge", "47.2.0")
fn loader_dep(profile: &crate::Profile) -> Option<(String, String)> {
    let id = profile.loader_version.as_deref()?;
    match profile.loader.as_str() {
        "fabric" => {
            let v = id
                .strip_prefix("fabric-loader-")?
                .strip_suffix(&format!("-{}", profile.version))?;
            Some(("fabric-loader".into(), v.into()))
        }
        "forge" => {
            let v = id.strip_prefix(&format!("{}-forge-", profile.version))?;
            Some(("forge".into(), v.into()))
        }
        _ => None,
    }
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    for e in fs::read_dir(dir).map_err(|e| format!("klasor okunamadi: {e}"))? {
        let p = e.map_err(|e| format!("klasor okunamadi: {e}"))?.path();
        if p.is_dir() {
            collect_files(&p, out)?;
        } else {
            out.push(p);
        }
    }
    Ok(())
}

fn safe_filename(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim().to_string();
    if clean.is_empty() {
        "paket".to_string()
    } else {
        clean
    }
}

/// Profili .mrpack olarak disa aktarir. Kaydedilen dosya adini dondurur.
#[tauri::command]
pub async fn export_mrpack(app: tauri::AppHandle, profile_id: String) -> Result<String, String> {
    use std::io::Write as _;
    use tauri::Emitter as _;

    // 1) Profil + ornek klasoru
    let profiles = crate::read_profiles(&app)?;
    let p = profiles
        .iter()
        .find(|p| p.id == profile_id)
        .ok_or("profil bulunamadi")?
        .clone();
    let inst = instance_dir(&app, &p.id)?;

    // 2) Kaydet yeri sec
    let default_name = format!("{}.mrpack", safe_filename(&p.name));
    let dest = tokio::task::spawn_blocking(move || {
        rfd::FileDialog::new()
            .add_filter("Modrinth paketi (.mrpack)", &["mrpack"])
            .set_file_name(&default_name)
            .save_file()
    })
    .await
    .map_err(|e| format!("kaydet penceresi acilamadi: {e}"))?;
    let Some(mut dest) = dest else {
        return Err("iptal".into());
    };
    if dest.extension().is_none() {
        dest.set_extension("mrpack");
    }

    // 3) Modlari tara: etkin .jar'lar eslestirilir, gerisi overrides'e
    let mods_dir = inst.join("mods");
    let mut jars: Vec<PathBuf> = Vec::new();
    if mods_dir.is_dir() {
        for e in fs::read_dir(&mods_dir).map_err(|e| format!("mods okunamadi: {e}"))? {
            let path = e.map_err(|e| format!("mods okunamadi: {e}"))?.path();
            if path.is_file()
                && path.extension().is_some_and(|x| x == "jar")
                && !path.to_string_lossy().ends_with(".disabled")
            {
                jars.push(path);
            }
        }
    }
    let total = jars.len();
    let mut files: Vec<MrpackOutFile> = Vec::new();
    let mut override_paths: Vec<PathBuf> = Vec::new();
    for (done, jar) in jars.iter().enumerate() {
        let fname = jar
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let sha512 = sha512_file(jar)?;
        let mut hashes = std::collections::HashMap::new();
        hashes.insert("sha512".into(), sha512.clone());
        if let Some((url, sha1)) = modrinth_match(&sha512).await {
            if !sha1.is_empty() {
                hashes.insert("sha1".into(), sha1);
            } else {
                hashes.insert("sha1".into(), sha1_file(jar)?);
            }
            let mut env = std::collections::HashMap::new();
            env.insert("client".into(), "required".into());
            env.insert("server".into(), "optional".into());
            files.push(MrpackOutFile {
                path: format!("mods/{fname}"),
                hashes,
                env,
                downloads: vec![url],
            });
        } else {
            // Modrinth'te yok (CurseForge/elle): dosyayi gom
            override_paths.push(jar.clone());
        }
        let _ = app.emit("mrpack-progress", (done + 1, total.max(1)));
    }

    // 4) Diger dosyalari topla (mods/ haric tutuldu, skip listesi haric)
    let mut all: Vec<PathBuf> = Vec::new();
    if inst.is_dir() {
        collect_files(&inst, &mut all)?;
    }
    for path in all {
        let Ok(rel) = path.strip_prefix(&inst) else { continue };
        let mut it = rel.components();
        let first = it.next().map(|c| c.as_os_str().to_string_lossy().to_string());
        match first.as_deref() {
            Some("mods") => {} // yukarida islendi
            Some(d) if EXPORT_SKIP.contains(&d) => {}
            _ => override_paths.push(path),
        }
    }

    // 5) index.json
    let mut deps = std::collections::HashMap::new();
    deps.insert("minecraft".into(), p.version.clone());
    if let Some((k, v)) = loader_dep(&p) {
        deps.insert(k, v);
    }
    let index = MrpackOutIndex {
        format_version: 1,
        game: "minecraft".into(),
        version_id: "1.0.0".into(),
        name: p.name.clone(),
        dependencies: deps,
        files,
    };
    let index_json =
        serde_json::to_string_pretty(&index).map_err(|e| format!("json yazilamadi: {e}"))?;

    // 6) Zip yaz
    let out = fs::File::create(&dest).map_err(|e| format!("dosya olusturulamadi: {e}"))?;
    let mut w = zip::ZipWriter::new(out);
    let opts: zip::write::SimpleFileOptions = Default::default();
    w.start_file("modrinth.index.json", opts)
        .map_err(|e| format!("zip yazilamadi: {e}"))?;
    w.write_all(index_json.as_bytes())
        .map_err(|e| format!("zip yazilamadi: {e}"))?;
    for src in &override_paths {
        let Ok(rel) = src.strip_prefix(&inst) else { continue };
        let zippath = format!("overrides/{}", rel.to_string_lossy().replace('\\', "/"));
        w.start_file(&zippath, opts)
            .map_err(|e| format!("zip yazilamadi: {e}"))?;
        let mut f = fs::File::open(src).map_err(|e| format!("okunamadi: {e}"))?;
        std::io::copy(&mut f, &mut w).map_err(|e| format!("zip yazilamadi: {e}"))?;
    }
    w.finish().map_err(|e| format!("zip kapatilamadi: {e}"))?;

    Ok(dest
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default())
}
