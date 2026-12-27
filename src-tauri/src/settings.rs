use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

// ---------- Ayar modeli ----------
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default = "default_min_ram")]
    pub min_ram_mb: u32,
    #[serde(default = "default_max_ram")]
    pub max_ram_mb: u32,
    #[serde(default)]
    pub jvm_args: String,
    #[serde(default)]
    pub java_path: String,
    #[serde(default)]
    pub close_on_launch: bool,
    #[serde(default = "default_client_id")]
    pub client_id: String,
    #[serde(default)]
    pub cf_api_key: String,
    /// Discord Rich Presence App ID (bos = ozellik kapali).
    #[serde(default)]
    pub discord_app_id: String,
}

fn default_client_id() -> String {
    crate::auth::DEFAULT_CLIENT_ID.to_string()
}

// Auth ile ayni service; anahtar Windows Credential Manager'da sifreli durur
const KEYRING_SERVICE: &str = "fanet-launcher";
const CF_KEY_ACCOUNT: &str = "cf-api-key";

/// Ayarlardan tek alan okuyan ortak yardimci (dosya yoksa default).
fn read_settings_file(app: &tauri::AppHandle) -> AppSettings {
    let Ok(file) = settings_file(app) else {
        return AppSettings::default();
    };
    match fs::read_to_string(&file) {
        Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
        Err(_) => AppSettings::default(),
    }
}

/// Auth icin sakli Client ID (bos olabilir = gomulu varsayilani kullan).
pub fn get_client_id(app: &tauri::AppHandle) -> String {
    read_settings_file(app).client_id
}

/// CurseForge API anahtari (bos = sadece Modrinth taranir).
/// Windows Credential Manager'da (DPAPI sifreli) tutulur; settings.json'daki
/// duz metin kopya yalnizca eski surumden gelen anahtarlar icin fallback.
pub fn get_cf_api_key(app: &tauri::AppHandle) -> String {
    if let Ok(entry) = keyring::Entry::new(KEYRING_SERVICE, CF_KEY_ACCOUNT) {
        if let Ok(k) = entry.get_password() {
            return k;
        }
    }
    read_settings_file(app).cf_api_key
}

fn default_min_ram() -> u32 {
    1024
}
fn default_max_ram() -> u32 {
    4096
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            min_ram_mb: default_min_ram(),
            max_ram_mb: default_max_ram(),
            jvm_args: String::new(),
            java_path: String::new(),
            close_on_launch: false,
            client_id: default_client_id(),
            cf_api_key: String::new(),
            discord_app_id: String::new(),
        }
    }
}

fn settings_file(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(crate::minecraft::fanet_root(app)?.join("settings.json"))
}

/// Keyfi kod yuklemeye izin veren JVM argumanlarini engelle (agent/bootclasspath/debug + kutuphane yolu).
/// `add-opens`/`add-exports` bilerek serbest: modlar (Forge vb.) bunlara ihtiyac duyar.
pub fn blocked_jvm_arg(args: &str) -> Option<String> {
    const BLOCKED: &[&str] = &[
        "javaagent",
        "agentlib",
        "agentpath",
        "bootclasspath",
        "xbootclasspath",
        "xdebug",
        "xrunjdwp",
        "jdwp=",
        "java.library.path",
        "java.class.path",
    ];
    const BLOCKED_EXACT: &[&str] = &["-cp", "-classpath"];
    let lower = args.to_lowercase();
    for token in lower.split_whitespace() {
        for bad in BLOCKED {
            if token.contains(bad) {
                return Some(token.to_string());
            }
        }
        // "-cp" baska bayragin parcasi olmasin diye tam eslesme
        if BLOCKED_EXACT.contains(&token) {
            return Some(token.to_string());
        }
    }
    None
}

#[tauri::command]
pub fn get_settings(app: tauri::AppHandle) -> Result<AppSettings, String> {
    let file = settings_file(&app)?;
    let mut s = if !file.exists() {
        AppSettings::default()
    } else {
        let raw = fs::read_to_string(&file).map_err(|e| format!("okunamadi: {e}"))?;
        if raw.trim().is_empty() {
            AppSettings::default()
        } else {
            serde_json::from_str(&raw).map_err(|e| format!("json bozuk: {e}"))?
        }
    };
    // Anahtar keyring'den gelir; JSON'da duz metin kopyasi olmaz
    s.cf_api_key = get_cf_api_key(&app);
    Ok(s)
}

#[tauri::command]
pub fn save_settings(app: tauri::AppHandle, mut settings: AppSettings) -> Result<(), String> {
    if settings.min_ram_mb < 512 || settings.max_ram_mb < 512 {
        return Err("RAM en az 512 MB olmali".into());
    }
    if settings.min_ram_mb > settings.max_ram_mb {
        return Err("min RAM, maks RAM'den buyuk olamaz".into());
    }
    if let Some(bad) = blocked_jvm_arg(&settings.jvm_args) {
        return Err(format!("yasakli JVM argumani: {bad}"));
    }
    // Ozel Java yolu kayitta dogrulanir: calismayan/yanlis dosya oyunu bozmasin.
    if !settings.java_path.trim().is_empty() {
        let custom = settings.java_path.trim().to_string();
        let out = std::process::Command::new(&custom)
            .arg("-version")
            .output()
            .map_err(|e| format!("java yolu calistirilamadi ({custom}): {e}"))?;
        if !out.status.success() {
            return Err(format!("java yolu gecerli degil ({custom})"));
        }
    }
    if settings.max_ram_mb > 32768 {
        return Err("maks RAM 32 GB'yi gecemez".into());
    }
    // CF anahtarini keyring'e yaz (DPAPI sifreli), JSON'a asla duz metin dusmesin.
    // Bos birakildiginda mevcut anahtar korunur (dokunma).
    if !settings.cf_api_key.trim().is_empty() {
        let entry = keyring::Entry::new(KEYRING_SERVICE, CF_KEY_ACCOUNT)
            .map_err(|e| format!("keyring acilamadi: {e}"))?;
        entry
            .set_password(settings.cf_api_key.trim())
            .map_err(|e| format!("CF anahtari saklanamadi: {e}"))?;
    }
    settings.cf_api_key = String::new();
    let file = settings_file(&app)?;
    let raw =
        serde_json::to_string_pretty(&settings).map_err(|e| format!("json yazilamadi: {e}"))?;
    // Atomik yazma: yarim settings.json ile acilisi bozma
    let tmp = file.with_extension("json.tmp");
    fs::write(&tmp, raw).map_err(|e| format!("dosya yazilamadi: {e}"))?;
    fs::rename(&tmp, &file).map_err(|e| format!("dosya tasinamadi: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yasakli_argumanlar() {
        assert!(blocked_jvm_arg("-Djava.library.path=/tmp/x").is_some());
        assert!(blocked_jvm_arg("-cp evil.jar").is_some());
        assert!(blocked_jvm_arg("-classpath evil.jar").is_some());
        assert!(blocked_jvm_arg("-javaagent:x.jar").is_some());
        // Masumlar gecmeli
        assert!(blocked_jvm_arg("-Xms2G -Dfoo=cp -XX:+UseG1GC").is_none());
        assert!(blocked_jvm_arg("").is_none());
    }
}
