use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Emitter, Manager};

// ---------- Mojang version manifest ----------
pub const VERSION_MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestVersion {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct ManifestRoot {
    versions: Vec<ManifestVersion>,
}

#[tauri::command]
pub async fn list_minecraft_versions(kind: Option<String>) -> Result<Vec<ManifestVersion>, String> {
    let root: ManifestRoot = http()
        .get(VERSION_MANIFEST_URL)
        .send()
        .await
        .map_err(|e| format!("manifest indirilemedi: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP hata: {e}"))?
        .json()
        .await
        .map_err(|e| format!("manifest cozulemeedi: {e}"))?;
    let kind = kind.unwrap_or_else(|| "release".into());
    Ok(root
        .versions
        .into_iter()
        .filter(|v| kind == "all" || v.kind == kind)
        .collect())
}

/// Tek surumun manifest girdisini bulur. `take()` kesintisine takilmamak icin
/// tam listede arama yapar; Library'deki "manifest'te X yok" hatasinin cozumu.
#[tauri::command]
pub async fn resolve_version(version: String) -> Result<ManifestVersion, String> {
    let want = version.trim().to_string();
    if !is_valid_version(&want) {
        return Err("gecersiz surum".into());
    }
    let root: ManifestRoot = http()
        .get(VERSION_MANIFEST_URL)
        .send()
        .await
        .map_err(|e| format!("manifest indirilemedi: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP hata: {e}"))?
        .json()
        .await
        .map_err(|e| format!("manifest cozulemedi: {e}"))?;
    root.versions
        .into_iter()
        .find(|v| v.id == want)
        .ok_or_else(|| format!("manifest'te {want} yok (yazim: ornek 1.21, 1.20.4)"))
}

// ---------- Kurulum durumu ----------
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallStatus {
    pub version: String,
    pub installed: bool,
    pub client_jar: bool,
    pub libraries_ok: bool,
    pub assets_ok: bool,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DlProgress {
    pub version: String,
    pub phase: String,
    pub done: usize,
    pub total: usize,
    pub pct: u8,
}

pub fn fanet_root(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("veri klasoru bulunamadi: {e}"))?;
    let fanet = dir.parent().map(|p| p.join("fanet")).unwrap_or(dir);
    fs::create_dir_all(&fanet).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
    Ok(fanet)
}

pub fn is_valid_version(v: &str) -> bool {
    if v.len() < 1 || v.len() > 32 {
        return false;
    }
    if v.contains("..") || v.contains('/') || v.contains('\\') {
        return false;
    }
    v.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' || c == '+')
}

pub fn version_dir(app: &tauri::AppHandle, version: &str) -> Result<PathBuf, String> {
    Ok(fanet_root(app)?.join("versions").join(version))
}

pub fn libraries_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(fanet_root(app)?.join("libraries"))
}

pub fn assets_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(fanet_root(app)?.join("assets"))
}

#[tauri::command]
pub fn install_status(app: tauri::AppHandle, version: String) -> Result<InstallStatus, String> {
    if !is_valid_version(&version) {
        return Err("gecersiz surum".into());
    }
    let dir = version_dir(&app, &version)?;
    let jar = dir.join(format!("{version}.jar"));
    let marker = dir.join(".installed");
    let client_ok = jar.exists();
    // libraries/assets kabaca marker ile anlasilir
    let full = marker.exists() && client_ok;
    Ok(InstallStatus {
        version,
        installed: full,
        client_jar: client_ok,
        libraries_ok: full,
        assets_ok: full,
        path: dir.to_string_lossy().to_string(),
    })
}

// ---------- Mojang paket modeli ----------
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct VersionPackage {
    pub id: String,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    #[serde(rename = "minecraftArguments", default)]
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub arguments: Option<PkgArguments>,
    /// Fabric/Forge paketlerinde bu alanlar yok (vanilla'dan miras alinir)
    #[serde(rename = "assetIndex", default)]
    pub asset_index: AssetIndexRef,
    #[serde(default)]
    pub downloads: PkgDownloads,
    #[serde(default)]
    pub libraries: Vec<Library>,
    /// Bu paketin uzanacagi vanilla surumu (Fabric/Forge sozlesmesi)
    #[serde(rename = "inheritsFrom", default)]
    pub inherits_from: Option<String>,
    /// Client jar'i hangi surum klasorunde (vanilla id). Miras zincirinde kok.
    #[serde(default)]
    pub jar: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct PkgArguments {
    #[serde(default)]
    pub game: Vec<ArgValue>,
    #[serde(default)]
    pub jvm: Vec<ArgValue>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(untagged)]
pub enum ArgValue {
    Str(String),
    Complex { rules: Vec<Rule>, value: ArgMulti },
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(untagged)]
pub enum ArgMulti {
    One(String),
    Many(Vec<String>),
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Rule {
    pub action: String, // allow | disallow
    #[serde(default)]
    pub os: Option<OsRule>,
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct OsRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct AssetIndexRef {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub sha1: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub url: String,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct PkgDownloads {
    #[serde(default)]
    pub client: Artifact,
    #[serde(default)]
    pub server: Artifact,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct Artifact {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub sha1: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Library {
    pub name: String,
    /// Eski stil (Fabric meta): maven kok URL — yol isimden cikarilir
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub downloads: Option<LibDownloads>,
    #[serde(default)]
    pub rules: Option<Vec<Rule>>,
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default)]
    pub extract: Option<Extract>,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct LibDownloads {
    #[serde(default)]
    pub artifact: Option<LibArtifact>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, LibArtifact>>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct LibArtifact {
    pub path: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

fn os_matches(rule: &Rule) -> bool {
    // features iceren kurallar (ornek: has_custom_resolution) bizde yok sayilir
    if let Some(f) = &rule.features {
        if !f.is_empty() {
            return false;
        }
    }
    if let Some(os) = &rule.os {
        if let Some(name) = &os.name {
            let cur = if cfg!(target_os = "windows") {
                "windows"
            } else if cfg!(target_os = "macos") {
                "osx"
            } else {
                "linux"
            };
            if name != cur {
                return false;
            }
        }
        if let Some(arch) = &os.arch {
            let cur = if cfg!(target_arch = "x86_64") {
                "x64"
            } else if cfg!(target_arch = "x86") {
                "x86"
            } else {
                "unknown"
            };
            if arch != cur && arch != "unknown" {
                // Mojang bazen "x86" ister; x64'te x86 kuralini es gecme
                return false;
            }
        }
    }
    true
}

pub fn rule_allows(rules: &Option<Vec<Rule>>) -> bool {
    let Some(rules) = rules else {
        return true;
    };
    // Son eslesen kural kazanir; hicbiri eslesmezse disallow
    let mut allowed = false;
    let mut matched = false;
    for r in rules {
        if os_matches(r) {
            matched = true;
            allowed = r.action == "allow";
        }
    }
    if matched {
        allowed
    } else {
        false
    }
}

pub(crate) fn sha1_of(path: &PathBuf) -> Option<String> {
    let mut f = fs::File::open(path).ok()?;
    use sha1::{Digest, Sha1};
    let mut h = Sha1::new();
    std::io::copy(&mut f, &mut h).ok()?;
    Some(hex_str(&h.finalize()))
}

pub(crate) fn sha512_of(path: &PathBuf) -> Option<String> {
    let mut f = fs::File::open(path).ok()?;
    use sha2::{Digest, Sha512};
    let mut h = Sha512::new();
    std::io::copy(&mut f, &mut h).ok()?;
    Some(hex_str(&h.finalize()))
}

fn hex_str(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn file_valid(path: &PathBuf, sha1: &str, size: u64) -> bool {
    if let Ok(meta) = fs::metadata(path) {
        if meta.len() != size {
            return false;
        }
        if sha1.is_empty() {
            return true;
        }
        return sha1_of(path).as_deref() == Some(sha1);
    }
    false
}

/// Paylasilan HTTP istemcisi: 30s istek timeout — reqwest'te default yok,
/// asili kalan baglanti butun kurulumu blokluyordu.
pub(crate) fn http() -> &'static reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .connect_timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap_or_default()
    })
}

/// Indirme kaynaklari: yalnizca bu host'lar (redirect sonrasi final host gecerlidir).
fn dl_host_ok(host: &str) -> bool {
    const EXACT: &[&str] = &[
        "piston-meta.mojang.com",
        "launchermeta.mojang.com",
        "piston-data.mojang.com",
        "launcher.mojang.com",
        "libraries.minecraft.net",
        "resources.download.minecraft.net",
        "meta.fabricmc.net",
        "maven.fabricmc.net",
        "files.minecraftforge.net",
        "maven.minecraftforge.net",
        "api.modrinth.com",
        "cdn.modrinth.com",
        "api.curseforge.com",
        "edge.forgecdn.net",
        "mediafilez.forgecdn.net",
        "api.adoptium.net",
        "objects.githubusercontent.com",
        "api.papermc.io",
        "fill.papermc.io",
        "fill-data.papermc.io",
        "bmclapi2.bangbang93.com",
    ];
    EXACT.contains(&host)
        || host.ends_with(".mojang.com")
        || host.ends_with(".minecraft.net")
        || host.ends_with(".fabricmc.net")
        || host.ends_with(".papermc.io")
        || host.ends_with(".modrinth.com")
        || host.ends_with(".forgecdn.net")
        || host.ends_with(".adoptium.net")
        || host.ends_with(".githubusercontent.com")
        || host.ends_with(".bangbang93.com")
}

/// Tek dosya ust siniri (disk doldurmaya karsi).
pub(crate) const MAX_DL_BYTES: u64 = 1024 * 1024 * 1024; // 1 GB

/// Arsiv acma toplam kotasi (zip bomb engeli).
pub(crate) const UNZIP_CAP_BYTES: u64 = 4 * 1024 * 1024 * 1024; // 4 GB

/// Kota korumali kopya: `left` biterse hata verir.
pub(crate) fn copy_capped<R: std::io::Read, W: std::io::Write>(
    mut r: R,
    mut w: W,
    left: &mut u64,
) -> Result<(), String> {
    let mut buf = [0u8; 65536];
    loop {
        let n = r.read(&mut buf).map_err(|e| format!("okunamadi: {e}"))?;
        if n == 0 {
            break;
        }
        if n as u64 > *left {
            return Err("arsiv cok buyuk (kota asildi)".into());
        }
        *left -= n as u64;
        w.write_all(&buf[..n])
            .map_err(|e| format!("yazilamadi: {e}"))?;
    }
    Ok(())
}

async fn dl_to_with<F>(url: &str, dest: &PathBuf, mut on_chunk: F) -> Result<(), String>
where
    F: FnMut(u64),
{
    use tokio::io::AsyncWriteExt;
    let mut resp = http()
        .get(url)
        .send()
        .await
        .map_err(|e| format!("indirilemedi {url}: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP hata {url}: {e}"))?;
    // Redirect sonrasi final host izinli olmali
    if !dl_host_ok(resp.url().host_str().unwrap_or("")) {
        return Err("indirme kaynagina izin yok".into());
    }
    // Onden boyut siniri (header yalan soyleyebilir, asagida sayaç da var)
    if resp.content_length().is_some_and(|n| n > MAX_DL_BYTES) {
        return Err("dosya cok buyuk (1 GB sinir)".into());
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
    }
    let mut f = tokio::fs::File::create(dest)
        .await
        .map_err(|e| format!("dosya olusturulamadi: {e}"))?;
    // Stream ile yaz: 20MB+ client jar'i RAM'e yigmaz (kota korumali)
    let mut written = 0u64;
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("okunamadi {url}: {e}"))?
    {
        written += chunk.len() as u64;
        if written > MAX_DL_BYTES {
            drop(resp);
            let _ = tokio::fs::remove_file(dest).await;
            return Err("dosya cok buyuk (1 GB sinir)".into());
        }
        f.write_all(&chunk)
            .await
            .map_err(|e| format!("dosya yazilamadi: {e}"))?;
        on_chunk(written);
    }
    f.flush().await.map_err(|e| format!("dosya yazilamadi: {e}"))?;
    Ok(())
}

async fn dl_to(url: &str, dest: &PathBuf) -> Result<(), String> {
    dl_to_with(url, dest, |_| {}).await
}

async fn dl_retry_with<F>(url: &str, dest: &PathBuf, mut on_chunk: F) -> Result<(), String>
where
    F: FnMut(u64),
{
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("yalnizca http(s) indirilebilir".into());
    }
    let mut last = String::new();
    for attempt in 1..=5u64 {
        match dl_to_with(url, dest, &mut on_chunk).await {
            Ok(_) => return Ok(()),
            Err(e) => {
                last = e;
                let _ = fs::remove_file(dest);
                if attempt < 5 {
                    tokio::time::sleep(std::time::Duration::from_secs(1 << (attempt - 1))).await;
                }
            }
        }
    }
    Err(format!("5 denemede basarisiz: {last}"))
}

/// 5 denemeli indirme: CDN kopmalari / zaman asimlari icin. Denemeler arasi
/// artan bekleme (1s, 2s, 4s, 8s) + yarim dosya birakmamak icin temizlik.
/// Manifest/paket girdisindeki bagil yolu tabana guvenle birlestir.
/// Mutlak yol ve `..` reddedilir (keyfi yola yazmayi engeller).
pub(crate) fn safe_join(base: &std::path::Path, rel: &str) -> Result<PathBuf, String> {
    let p = std::path::Path::new(rel);
    if p.is_absolute()
        || p
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err(format!("gecersiz dosya yolu: {rel}"));
    }
    Ok(base.join(p))
}

/// Manifest yalnizca Mojang'dan gelir (sahte manifestle keyfi indirme engeli).
fn check_manifest_url(url: &str) -> Result<(), String> {
    let u = url::Url::parse(url).map_err(|_| "gecersiz manifest adresi")?;
    if !matches!(u.scheme(), "http" | "https") {
        return Err("gecersiz manifest adresi".into());
    }
    if ![
        "piston-meta.mojang.com",
        "launchermeta.mojang.com",
        "piston-data.mojang.com",
    ]
    .contains(&u.host_str().unwrap_or(""))
    {
        return Err("manifest yalnizca Mojang'dan alinabilir".into());
    }
    Ok(())
}

pub(crate) async fn dl_retry(url: &str, dest: &PathBuf) -> Result<(), String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("yalnizca http(s) indirilebilir".into());
    }
    let mut last = String::new();
    for attempt in 1..=5u64 {
        match dl_to(url, dest).await {
            Ok(_) => return Ok(()),
            Err(e) => {
                last = e;
                let _ = fs::remove_file(dest);
                if attempt < 5 {
                    tokio::time::sleep(std::time::Duration::from_secs(1 << (attempt - 1))).await;
                }
            }
        }
    }
    Err(format!("5 denemede basarisiz: {last}"))
}

/// Asset indirme: Mojang CDN once, duserse BMCLAPI yedek mirror'i.
/// Iki kaynak da duserse hata verir.
async fn dl_asset(hash: &str, dest: &PathBuf) -> Result<(), String> {
    if hash.len() < 2 {
        return Err("gecersiz asset hash".into());
    }
    let sub = &hash[..2];
    let official = format!("https://resources.download.minecraft.net/{sub}/{hash}");
    match dl_retry(&official, dest).await {
        Ok(()) => Ok(()),
        Err(e) => {
            let mirror = format!("https://bmclapi2.bangbang93.com/assets/{sub}/{hash}");
            dl_retry(&mirror, dest)
                .await
                .map_err(|m| format!("official: {e} | mirror: {m}"))
        }
    }
}


fn emit(app: &tauri::AppHandle, version: &str, phase: &str, done: usize, total: usize, pct: u8) {
    let _ = app.emit(
        "dl-progress",
        DlProgress {
            version: version.to_string(),
            phase: phase.to_string(),
            done,
            total,
            pct,
        },
    );
}

fn byte_pct(done: u64, total: u64) -> u8 {
    if total == 0 {
        return 99;
    }
    ((done.saturating_mul(100)) / total).min(99) as u8
}

fn extract_natives(zip_path: &PathBuf, out_dir: &PathBuf, exclude: &[String]) -> Result<(), String> {
    let f = fs::File::open(zip_path).map_err(|e| format!("zip acilamadi: {e}"))?;
    let mut zip = zip::ZipArchive::new(f).map_err(|e| format!("zip bozuk: {e}"))?;
    fs::create_dir_all(out_dir).map_err(|e| format!("natives klasoru olusturulamadi: {e}"))?;
    let mut left = UNZIP_CAP_BYTES;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| format!("zip girdisi: {e}"))?;
        let name = entry.name().to_string();
        if entry.is_dir() {
            continue;
        }
        // Zip-Slip korumasi: mutlak yol / ust dizin referansi iceren girdileri atla
        {
            use std::path::Component;
            let p = std::path::Path::new(&name);
            if p.is_absolute()
                || p.components().any(|c| {
                    matches!(
                        c,
                        Component::ParentDir | Component::RootDir | Component::Prefix(_)
                    )
                })
            {
                continue;
            }
        }
        if name.starts_with("META-INF") {
            continue;
        }
        if exclude.iter().any(|ex| {
            if ex.ends_with('/') {
                name.starts_with(ex)
            } else {
                name == *ex
            }
        }) {
            continue;
        }
        let dest = out_dir.join(&name);
        // Birlestirilmis yol disari tasmasin (ne olur ne olmaz ikinci kontrol)
        if !dest.starts_with(out_dir) {
            continue;
        }
        if let Some(p) = dest.parent() {
            fs::create_dir_all(p).map_err(|e| format!("klasor: {e}"))?;
        }
        let mut out =
            fs::File::create(&dest).map_err(|e| format!("cikarilamadi {name}: {e}"))?;
        copy_capped(&mut entry, &mut out, &mut left).map_err(|e| format!("yazilamadi {name}: {e}"))?;
    }
    Ok(())
}

pub async fn fetch_package(manifest_url: &str) -> Result<VersionPackage, String> {
    check_manifest_url(manifest_url)?;
    http()
        .get(manifest_url)
        .send()
        .await
        .map_err(|e| format!("surum paketi indirilemedi: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP hata: {e}"))?
        .json::<VersionPackage>()
        .await
        .map_err(|e| format!("surum paketi cozulemedi: {e}"))
}

#[tauri::command]
pub async fn download_minecraft(
    app: tauri::AppHandle,
    version: String,
    manifest_url: String,
) -> Result<InstallStatus, String> {
    if !is_valid_version(&version) {
        return Err("gecersiz surum".into());
    }
    let vdir = version_dir(&app, &version)?;
    let libs = libraries_dir(&app)?;
    let _assets = assets_dir(&app)?;
    fs::create_dir_all(&vdir).map_err(|e| format!("klasor olusturulamadi: {e}"))?;

    // Hizli yol: marker varsa kurulu say
    let marker = vdir.join(".installed");
    let jar_path = vdir.join(format!("{version}.jar"));
    if marker.exists() && jar_path.exists() {
        return Ok(InstallStatus {
            version,
            installed: true,
            client_jar: true,
            libraries_ok: true,
            assets_ok: true,
            path: vdir.to_string_lossy().to_string(),
        });
    }

    let pkg = fetch_package(&manifest_url).await?;
    emit(&app, &version, "client", 0, 1, 2);

    // Indirme oncesi eksik dosya ve toplam byte hesabini yap (gercek oranli bar, sifir ekstra is)
    let need_client = !file_valid(&jar_path, &pkg.downloads.client.sha1, pkg.downloads.client.size);
    let client_bytes = if need_client {
        pkg.downloads.client.size.max(1)
    } else {
        0
    };

    let natives_dir = vdir.join("natives");
    fs::create_dir_all(&natives_dir).map(|_| ()).unwrap_or(());
    let mut needed: Vec<(PathBuf, LibArtifact)> = Vec::new();
    let mut native_zips: Vec<(PathBuf, LibArtifact, Vec<String>)> = Vec::new();

    for lib in &pkg.libraries {
        if !rule_allows(&lib.rules) {
            continue;
        }
        let Some(dls) = &lib.downloads else {
            continue;
        };
        if let Some(art) = &dls.artifact {
            let dest = safe_join(&libs, &art.path)?;
            if !file_valid(&dest, &art.sha1, art.size) {
                needed.push((
                    dest,
                    LibArtifact {
                        path: art.path.clone(),
                        sha1: art.sha1.clone(),
                        size: art.size,
                        url: art.url.clone(),
                    },
                ));
            }
        }
        // natives: windows anahtari
        if let Some(nat) = &lib.natives {
            if let Some(key) = nat.get("windows").or_else(|| nat.get("osx")).or_else(|| nat.get("linux")) {
                // classifiers icinde "${arch}" yerine 64 yazilmis hali Mojang'dan gelir;
                // bazen anahtar yerine degerde degisken olur.
                let classifier_key = key.replace("${arch}", "64");
                if let Some(classifiers) = &dls.classifiers {
                    if let Some(nart) = classifiers.get(&classifier_key) {
                        let tmp = safe_join(&libs, &nart.path)?;
                        if !file_valid(&tmp, &nart.sha1, nart.size) {
                            native_zips.push((
                                tmp,
                                LibArtifact {
                                    path: nart.path.clone(),
                                    sha1: nart.sha1.clone(),
                                    size: nart.size,
                                    url: nart.url.clone(),
                                },
                                lib.extract
                                    .as_ref()
                                    .map(|e| e.exclude.clone())
                                    .unwrap_or_default(),
                            ));
                        } else {
                            // Zaten inmis zip varsa yine de cikar (idempotent)
                            let _ = extract_natives(
                                &tmp,
                                &natives_dir,
                                &lib.extract
                                    .as_ref()
                                    .map(|e| e.exclude.clone())
                                    .unwrap_or_default(),
                            );
                        }
                    }
                }
            }
        }
    }

    let (objects_dir, missing_assets) = plan_missing_assets(&app, &pkg.asset_index).await?;
    let libs_bytes: u64 = needed.iter().map(|(_, a)| a.size.max(1)).sum::<u64>()
        + native_zips.iter().map(|(_, a, _)| a.size.max(1)).sum::<u64>();
    let assets_bytes: u64 = missing_assets.iter().map(|o| o.size.max(1)).sum();
    let total_bytes = (client_bytes + libs_bytes + assets_bytes).max(1);
    let mut done_bytes = 0u64;

    // 1) client jar (100 ms throttle ile gercek byte akisi)
    if need_client {
        let mut last_emit = std::time::Instant::now()
            .checked_sub(std::time::Duration::from_millis(200))
            .unwrap_or_else(std::time::Instant::now);
        let mut last_pct = 0u8;
        dl_retry_with(&pkg.downloads.client.url, &jar_path, |written| {
            let cur = done_bytes + written.min(client_bytes);
            let p = byte_pct(cur, total_bytes);
            if p != last_pct && last_emit.elapsed() >= std::time::Duration::from_millis(100) {
                last_pct = p;
                last_emit = std::time::Instant::now();
                emit(&app, &version, "client", p as usize, 100, p);
            }
        })
        .await?;
        if sha1_of(&jar_path).as_deref() != Some(pkg.downloads.client.sha1.as_str()) {
            let _ = fs::remove_file(&jar_path);
            return Err("client SHA1 uyusmuyor".into());
        }
        done_bytes += client_bytes;
        emit(
            &app,
            &version,
            "client",
            1,
            1,
            byte_pct(done_bytes, total_bytes),
        );
    }
    // Paket json'unu sakla (launcher classpath icin okuyacak)
    let _ = fs::write(
        vdir.join(format!("{version}.json")),
        serde_json::to_string_pretty(&pkg).unwrap_or_default(),
    );

    // 2) libraries + natives
    let total = needed.len() + native_zips.len();
    let mut done = 0usize;
    for (dest, art) in needed {
        dl_retry(&art.url, &dest).await?;
        if !file_valid(&dest, &art.sha1, art.size) {
            return Err(format!("kutuphane bozuk: {}", art.path));
        }
        done += 1;
        done_bytes += art.size.max(1);
        emit(
            &app,
            &version,
            "libraries",
            done,
            total.max(1),
            byte_pct(done_bytes, total_bytes),
        );
    }
    for (dest, art, exclude) in native_zips {
        dl_retry(&art.url, &dest).await?;
        if !file_valid(&dest, &art.sha1, art.size) {
            return Err(format!("natives bozuk: {}", art.path));
        }
        extract_natives(&dest, &natives_dir, &exclude)?;
        done += 1;
        done_bytes += art.size.max(1);
        emit(
            &app,
            &version,
            "natives",
            done,
            total.max(1),
            byte_pct(done_bytes, total_bytes),
        );
    }

    // 3) assets
    if !missing_assets.is_empty() {
        download_missing_assets(
            &app,
            objects_dir,
            missing_assets,
            &version,
            done_bytes,
            total_bytes,
        )
        .await?;
    }

    let _ = fs::write(&marker, format!("{} ok", pkg.id));
    emit(&app, &version, "done", 1, 1, 100);

    Ok(InstallStatus {
        version,
        installed: true,
        client_jar: true,
        libraries_ok: true,
        assets_ok: true,
        path: vdir.to_string_lossy().to_string(),
    })
}

#[derive(Debug, Deserialize, Serialize)]
struct AssetIndex {
    objects: HashMap<String, AssetObj>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
struct AssetObj {
    hash: String,
    size: u64,
}

async fn plan_missing_assets(
    app: &tauri::AppHandle,
    ref_: &AssetIndexRef,
) -> Result<(PathBuf, Vec<AssetObj>), String> {
    let assets = assets_dir(app)?;
    let idx_dir = assets.join("indexes");
    fs::create_dir_all(&idx_dir).map_err(|e| format!("assets klasoru: {e}"))?;
    let idx_path = idx_dir.join(format!("{}.json", ref_.id));
    if !file_valid(&idx_path, &ref_.sha1, ref_.size) {
        dl_retry(&ref_.url, &idx_path).await?;
    }
    let raw = fs::read_to_string(&idx_path).map_err(|e| format!("asset index okunamadi: {e}"))?;
    let index: AssetIndex =
        serde_json::from_str(&raw).map_err(|e| format!("asset index bozuk: {e}"))?;
    let objects_dir = assets.join("objects");

    // Eksikleri topla
    // ponytail: boyut kontrolu (kesik indirmeyi yakalar); tam SHA1 ~500MB okur ve
    // install basina saniyeler katar — bozuk-ama-ayni-boyut dosya cikarsa hash ekle.
    let missing: Vec<AssetObj> = index
        .objects
        .values()
        .filter(|o| o.hash.len() >= 2)
        .filter(|o| {
            let dest = objects_dir.join(&o.hash[..2]).join(&o.hash);
            match fs::metadata(&dest) {
                Ok(m) => m.len() != o.size,
                Err(_) => true,
            }
        })
        .cloned()
        .collect();
    Ok((objects_dir, missing))
}

async fn download_missing_assets(
    app: &tauri::AppHandle,
    objects_dir: PathBuf,
    missing: Vec<AssetObj>,
    version: &str,
    base_bytes: u64,
    total_bytes: u64,
) -> Result<(), String> {
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    let total = missing.len();
    let emit_version = version.to_string();

    // 8 paralel is + retry: resources.download CDN'i tek sira 600+ dosyada
    // hem cok yavas hem tek kesinti tum kurulumu patlatiyordu.
    let sem = Arc::new(tokio::sync::Semaphore::new(8));
    let counter = Arc::new(AtomicUsize::new(0));
    let bytes_acc = Arc::new(AtomicU64::new(base_bytes));
    let mut set = tokio::task::JoinSet::new();

    for obj in missing {
        let permit = sem.clone().acquire_owned().await.unwrap();
        let app = app.clone();
        let emit_version = emit_version.clone();
        let counter = counter.clone();
        let bytes_acc = bytes_acc.clone();
        let dest = objects_dir.join(&obj.hash[..2]).join(&obj.hash);
        let sz = obj.size.max(1);
        set.spawn(async move {
            let res = dl_asset(&obj.hash, &dest).await;
            let done = counter.fetch_add(1, Ordering::Relaxed) + 1;
            let cur_bytes = bytes_acc.fetch_add(sz, Ordering::Relaxed) + sz;
            if done % 4 == 0 || done == total {
                emit(
                    &app,
                    &emit_version,
                    "assets",
                    done,
                    total.max(1),
                    byte_pct(cur_bytes, total_bytes),
                );
            }
            drop(permit);
            res
        });
    }

    let mut failures = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(Ok(())) => {}
            Ok(Err(e)) => failures.push(e),
            Err(e) => failures.push(format!("gorev hatasi: {e}")),
        }
    }
    if !failures.is_empty() {
        return Err(format!(
            "{} asset indirilemedi (baglantiyi kontrol edip tekrar deneyin). Ilk hata: {}",
            failures.len(),
            failures[0]
        ));
    }
    Ok(())
}

/// Maven koordinatindan (group:artifact:version[:classifier]) kutuphane icin
/// goreli jar yolunu cikarir. Fabric meta name+url stilinde kullanilir.
pub(crate) fn maven_path(name: &str) -> Result<String, String> {
    let parts: Vec<&str> = name.split(':').collect();
    if parts.len() < 3 || parts.len() > 5 {
        return Err(format!("gecersiz maven koordinati: {name}"));
    }
    let (group, artifact, version) = (parts[0], parts[1], parts[2]);
    let file = match parts.get(3) {
        Some(c) => format!("{artifact}-{version}-{c}.jar"),
        None => format!("{artifact}-{version}.jar"),
    };
    Ok(format!(
        "{}/{}/{}/{}",
        group.replace('.', "/"),
        artifact,
        version,
        file
    ))
}

/// Launcher'in classpath kurmasi icin kutuphane jar listesi.
pub fn classpath_jars(
    app: &tauri::AppHandle,
    pkg: &VersionPackage,
) -> Result<Vec<PathBuf>, String> {
    let libs = libraries_dir(app)?;
    let mut out = Vec::new();
    for lib in &pkg.libraries {
        if !rule_allows(&lib.rules) {
            continue;
        }
        if let Some(dls) = &lib.downloads {
            if let Some(art) = &dls.artifact {
                out.push(safe_join(&libs, &art.path)?);
                continue;
            }
        }
        // Eski stil (Fabric meta): downloads yok, yol isimden cikarilir
        if lib.url.is_some() {
            if let Ok(rel) = maven_path(&lib.name) {
                out.push(libs.join(rel));
            }
        }
    }
    Ok(out)
}

pub(crate) fn load_package_raw(app: &tauri::AppHandle, version: &str) -> Result<VersionPackage, String> {
    let p = version_dir(app, version)?.join(format!("{version}.json"));
    let raw = fs::read_to_string(&p).map_err(|e| format!("paket json yok (once indir): {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("paket json bozuk: {e}"))
}

/// inheritsFrom sozlesmesi: cocuk paketi vanilla ebeveynle birlestirir.
/// Ebeveynin argumanlari once (vanilla -cp), cocugunkiler sonra gelir.
fn merge_packages(parent: VersionPackage, child: VersionPackage) -> VersionPackage {
    let mut m = child.clone();
    m.libraries = parent.libraries.clone();
    m.libraries.extend(child.libraries);
    m.arguments = match (parent.arguments, child.arguments) {
        (Some(p), Some(c)) => Some(PkgArguments {
            game: [p.game, c.game].concat(),
            jvm: [p.jvm, c.jvm].concat(),
        }),
        (Some(p), None) => Some(p),
        (None, c) => c,
    };
    if m.minecraft_arguments.is_none() {
        m.minecraft_arguments = parent.minecraft_arguments;
    }
    if m.asset_index.id.is_empty() {
        m.asset_index = parent.asset_index;
    }
    if m.downloads.client.url.is_empty() {
        m.downloads = parent.downloads;
    }
    // Zincirin kokune ulasildi: client jar vanilla klasorundendir
    if m.jar.is_none() && parent.inherits_from.is_none() {
        m.jar = parent.jar.clone().or(Some(parent.id));
    }
    m.inherits_from = parent.inherits_from;
    m
}

/// Paketi okur ve varsa inheritsFrom zincirini vanilla paketle birlestirir.
/// Donen paket `jar` alani client jar'in hangi surum klasorunde oldugunu soyler.
pub fn load_package(app: &tauri::AppHandle, version: &str) -> Result<VersionPackage, String> {
    let mut pkg = load_package_raw(app, version)?;
    let mut guard = 0;
    while let Some(parent_id) = pkg.inherits_from.clone() {
        guard += 1;
        if guard > 5 {
            return Err("cok derin inheritsFrom zinciri".into());
        }
        pkg.inherits_from = None;
        let parent = load_package_raw(app, &parent_id)?;
        pkg = merge_packages(parent, pkg);
    }
    Ok(pkg)
}

#[cfg(test)]
mod tests {
    // Bilinen deger: fabric meta kutuphanelerinin maven yolu
    #[test]
    fn maven_yolu_cikarma() {
        assert_eq!(
            super::maven_path("net.fabricmc:fabric-loader:0.16.10").unwrap(),
            "net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar"
        );
        assert_eq!(
            super::maven_path("org.ow2.asm:asm:9.6:analysis").unwrap(),
            "org/ow2/asm/asm/9.6/asm-9.6-analysis.jar"
        );
        assert!(super::maven_path("fabric-loader").is_err());
    }

    #[test]
    fn guvenli_yollar() {
        let base = std::path::Path::new("C:\\fanet\\libraries");
        assert!(super::safe_join(base, "net/minecraft/client.jar").is_ok());
        assert!(super::safe_join(base, "../x.jar").is_err());
        assert!(super::safe_join(base, "..\\x.jar").is_err());
        assert!(super::safe_join(base, "C:\\Windows\\x.jar").is_err());
        assert!(super::safe_join(base, "/etc/x.jar").is_err());
    }

    #[test]
    fn manifest_kaynagi() {
        assert!(super::check_manifest_url(
            "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json"
        )
        .is_ok());
        assert!(super::check_manifest_url("https://evil.example.com/x.json").is_err());
        assert!(super::check_manifest_url("file:///etc/passwd").is_err());
    }

    #[test]
    fn indirme_kaynaklari() {
        assert!(super::dl_host_ok("cdn.modrinth.com"));
        assert!(super::dl_host_ok("objects.githubusercontent.com"));
        assert!(super::dl_host_ok("x.forgecdn.net"));
        assert!(!super::dl_host_ok("evil.example.com"));
        assert!(!super::dl_host_ok("mojang.com.evil.com"));
        assert!(!super::dl_host_ok(""));
    }

    #[test]
    fn kota_asimi() {
        let data = vec![7u8; 100];
        let mut left = 50u64;
        let mut out = Vec::new();
        assert!(super::copy_capped(&data[..], &mut out, &mut left).is_err());
        let mut left2 = 200u64;
        let mut out2 = Vec::new();
        assert!(super::copy_capped(&data[..], &mut out2, &mut left2).is_ok());
        assert_eq!(out2.len(), 100);
        assert_eq!(left2, 100);
    }
}
