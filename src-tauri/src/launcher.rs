use serde::{Deserialize, Serialize};
use std::fs;
use std::process::{Command, Stdio};

use crate::java::ensure_java_for;
use crate::minecraft::{classpath_jars, fanet_root, is_valid_version, load_package, rule_allows, ArgMulti, ArgValue};
use crate::settings::AppSettings;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchRequest {
    pub profile_id: String,
    pub profile_name: String,
    pub version: String,
    pub loader: String,
    pub username: String,
    #[serde(default)]
    pub uuid: Option<String>,
    #[serde(default)]
    pub token: Option<String>,
    /// "msa" (Microsoft) | "mojang" (offline). Bos/gecersizse mojang.
    #[serde(default)]
    pub user_type: Option<String>,
    /// Fabric/Forge kurulumunun surum id'si (orn "1.21.4-fabric-0.16.10").
    /// None = vanilla surum dogrudan baslatilir.
    #[serde(default)]
    pub loader_version: Option<String>,
    /// Favori sunucu (host[:port]) — 1.20+ --quickPlayMultiplayer ile.
    #[serde(default)]
    pub server: Option<String>,
}

/// Oyun kapaninca arayuze gonderilen durum (game-exit eventi).
#[derive(Clone, Serialize)]
pub struct GameExit {
    pub profile_id: String,
    pub profile: Option<crate::Profile>,
    pub minutes: i64,
    pub code: Option<i32>,
    /// Crash ipucu anahtari: oom | java | crash | unknown
    pub crash: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchResult {
    pub pid: u32,
    pub java_path: String,
    pub java_version: String,
    pub cmd_preview: String,
    pub game_dir: String,
    pub log_file: String,
}

fn load_settings_silent(app: &tauri::AppHandle) -> AppSettings {
    let file = fanet_root(app)
        .map(|r| r.join("settings.json"))
        .unwrap_or_default();
    if file.exists() {
        if let Ok(raw) = fs::read_to_string(&file) {
            if let Ok(s) = serde_json::from_str::<AppSettings>(&raw) {
                return s;
            }
        }
    }
    AppSettings::default()
}

/// Cevrimdisi UUID: Authlib'in OfflinePlayer:<isim> UUID'si.
/// Java `UUID.nameUUIDFromBytes`: duz MD5(isim) + v3/variant bitleri — namespace YOK.
pub(crate) fn offline_uuid(username: &str) -> String {
    use md5::{Digest, Md5};
    let mut h = Md5::new();
    h.update(format!("OfflinePlayer:{username}").as_bytes());
    let mut b = [0u8; 16];
    b.copy_from_slice(&h.finalize());
    b[6] = (b[6] & 0x0f) | 0x30; // version 3
    b[8] = (b[8] & 0x3f) | 0x80; // RFC4122 variant
    uuid::Uuid::from_slice(&b).expect("md5 16 bayt").to_string()
}

fn subst(template: &str, vars: &std::collections::HashMap<&str, String>) -> String {
    let mut s = template.to_string();
    for (k, v) in vars {
        s = s.replace(&format!("${{{k}}}"), v);
    }
    s
}

#[cfg(target_os = "windows")]
pub(crate) fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const STILL_ACTIVE: u32 = 259;
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut std::ffi::c_void;
        fn GetExitCodeProcess(handle: *mut std::ffi::c_void, code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut code: u32 = 0;
        let ok = GetExitCodeProcess(h, &mut code) != 0 && code == STILL_ACTIVE;
        CloseHandle(h);
        ok
    }
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn is_pid_alive(pid: u32) -> bool {
    std::path::Path::new(&format!("/proc/{pid}")).exists()
}

fn read_running_pid(game_dir: &std::path::Path) -> Option<u32> {
    let raw = fs::read_to_string(game_dir.join("last.pid")).ok()?;
    raw.trim().parse::<u32>().ok()
}

/// Yukleyici surum id'si (orn "fabric-loader-0.16.10-1.21.4"): yol tasiyamaz.
fn is_valid_loader_version(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 128
        && v
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// Token'i log/onerizlemede maskele (MC token dosyada kalmasin).
/// Kisa ("0" gibi offline) degerlere dokunmaz.
fn mask_token(s: &str, token: &str) -> String {
    if token.len() > 4 {
        s.replace(token, "***")
    } else {
        s.to_string()
    }
}

#[tauri::command]
pub async fn launch_game(app: tauri::AppHandle, req: LaunchRequest) -> Result<LaunchResult, String> {
    if req.username.trim().is_empty() {
        return Err("once giris yapin (oyuncu adi bos)".into());
    }
    // Guven siniri: profil ve yukleyici id'leri dosya yolu tasiyamaz.
    // (instance_dir icindeki is_valid_id ayni isi game_dir icin yapar.)
    crate::instance::instance_dir(&app, &req.profile_id)?;
    if let Some(lv) = req.loader_version.as_deref() {
        if !is_valid_loader_version(lv) {
            return Err("gecersiz yukleyici surumu".into());
        }
    }
    if !is_valid_version(&req.version) {
        return Err("gecersiz surum".into());
    }

    let settings = load_settings_silent(&app);
    if let Some(bad) = crate::settings::blocked_jvm_arg(&settings.jvm_args) {
        return Err(format!("yasakli JVM argumani: {bad}"));
    }
    let (java_path, java_version) = if !settings.java_path.trim().is_empty() {
        let custom = settings.java_path.trim().to_string();
        // Dogrulama: keyfi dosya calistirmayi engelle, gercekten java oldugunu kanitla
        let out = Command::new(&custom)
            .arg("-version")
            .output()
            .map_err(|e| format!("ozel java calistirilamadi ({custom}): {e}"))?;
        if !out.status.success() {
            return Err(format!("ozel java gecerli degil ({custom}): -version basarisiz"));
        }
        let combined =
            format!("{}\n{}", String::from_utf8_lossy(&out.stderr), String::from_utf8_lossy(&out.stdout));
        let ver = combined
            .lines()
            .next()
            .unwrap_or("ozel")
            .trim()
            .chars()
            .take(80)
            .collect::<String>();
        (custom, ver)
    } else {
        let picked = ensure_java_for(&app, &req.version)
            .await
            .map_err(|e| format!("{} icin Java hazirlanamadi: {e}", req.version))?;
        (picked.path, picked.version)
    };

    // Klasorler
    let root = fanet_root(&app)?;
    let game_dir = crate::instance::instance_dir(&app, &req.profile_id)?;
    fs::create_dir_all(&game_dir).map_err(|e| format!("oyun klasoru olusturulamadi: {e}"))?;
    // Cift baslatma engeli: onceki pid hala yasiyorsa yeni process acma
    if let Some(pid) = read_running_pid(&game_dir) {
        if is_pid_alive(pid) {
            return Err(format!("oyun zaten calisiyor (pid {pid}). Once onu kapatin."));
        }
        // Oyun kapanmis: bayrak dosyasini temizle (PID reuse yanlis uyarisini onler)
        let _ = fs::remove_file(game_dir.join("last.pid"));
    }
    let logs_dir = game_dir.join("logs");
    fs::create_dir_all(&logs_dir).map(|_| ()).unwrap_or(());
    // Yukleyici varsa onun paketini cöz (inheritsFrom ile vanilla'ya birlesir),
    // yoksa vanilla paketi. pkg.jar -> client jar'in oldugu surum klasoru.
    let ver_id = req
        .loader_version
        .clone()
        .unwrap_or_else(|| req.version.clone());
    let pkg = load_package(&app, &ver_id)?;
    let jar_id = pkg.jar.clone().unwrap_or_else(|| req.version.clone());
    let vdir = root.join("versions").join(&jar_id);
    let natives_dir = vdir.join("natives");
    let client_jar = vdir.join(format!("{jar_id}.jar"));
    if !client_jar.exists() {
        return Err(format!(
            "{} henuz indirilmedi. Kutuphane'den 'Indir' ile kurun.",
            jar_id
        ));
    }
    let assets_root = root.join("assets");

    // Classpath: kutuphaneler + client
    let mut cp_entries = classpath_jars(&app, &pkg)?;
    cp_entries.push(client_jar.clone());
    // Eksik jar kontrolu
    let missing: Vec<_> = cp_entries.iter().filter(|p| !p.exists()).collect();
    if !missing.is_empty() {
        return Err(format!(
            "{} kutuphane eksik ({} adet). Once 'Indir' adimini tekrar calistirin. Ornek: {}",
            req.version,
            missing.len(),
            missing[0].to_string_lossy()
        ));
    }
    let sep = if cfg!(target_os = "windows") { ";" } else { ":" };
    let classpath = cp_entries
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(sep);

    let uuid = req.uuid.clone().unwrap_or_else(|| offline_uuid(&req.username));
    let token = req.token.clone().unwrap_or_else(|| "0".to_string());
    let user_type = match req.user_type.as_deref() {
        Some("msa") => "msa".to_string(),
        _ => "mojang".to_string(),
    };

    let mut vars = std::collections::HashMap::new();
    vars.insert("auth_player_name", req.username.clone());
    vars.insert("version_name", ver_id.clone());
    vars.insert("game_directory", game_dir.to_string_lossy().to_string());
    vars.insert("assets_root", assets_root.to_string_lossy().to_string());
    vars.insert("assets_index_name", pkg.asset_index.id.clone());
    vars.insert("auth_uuid", uuid.clone());
    vars.insert("auth_access_token", token.clone());
    vars.insert("clientid", "fanet-launcher".to_string());
    vars.insert("auth_xuid", "0".to_string());
    vars.insert("user_type", user_type.clone());
    vars.insert("version_type", "release".to_string());
    vars.insert("natives_directory", natives_dir.to_string_lossy().to_string());
    vars.insert("launcher_name", "Fanet Launcher".to_string());
    vars.insert("launcher_version", "0.1.0".to_string());
    vars.insert("classpath", classpath.clone());

    // JVM argumanlari
    let mut jvm: Vec<String> = vec![
        format!("-Xms{}M", settings.min_ram_mb),
        format!("-Xmx{}M", settings.max_ram_mb),
    ];
    if !settings.jvm_args.trim().is_empty() {
        for a in settings.jvm_args.split_whitespace() {
            jvm.push(a.to_string());
        }
    }
    if let Some(args) = &pkg.arguments {
        for a in &args.jvm {
            match a {
                ArgValue::Str(s) => jvm.push(subst(s, &vars)),
                ArgValue::Complex { rules, value } => {
                    if !rule_allows(&Some(rules.clone())) {
                        continue;
                    }
                    match value {
                        ArgMulti::One(s) => jvm.push(subst(s, &vars)),
                        ArgMulti::Many(v) => {
                            for s in v {
                                jvm.push(subst(s, &vars));
                            }
                        }
                    }
                }
            }
        }
    } else {
        // Eski (<1.13) format
        jvm.push(format!(
            "-Djava.library.path={}",
            natives_dir.to_string_lossy()
        ));
        jvm.push("-cp".to_string());
        jvm.push(classpath.clone());
    }
    // natives her durumda tanimli olsun
    if !jvm.iter().any(|a| a.contains("java.library.path")) {
        jvm.push(format!(
            "-Djava.library.path={}",
            natives_dir.to_string_lossy()
        ));
    }

    // Oyun argumanlari
    let mut game_args: Vec<String> = Vec::new();
    if let Some(args) = &pkg.arguments {
        for a in &args.game {
            match a {
                ArgValue::Str(s) => game_args.push(subst(s, &vars)),
                ArgValue::Complex { rules, value } => {
                    if !rule_allows(&Some(rules.clone())) {
                        continue;
                    }
                    match value {
                        ArgMulti::One(s) => game_args.push(subst(s, &vars)),
                        ArgMulti::Many(v) => {
                            for s in v {
                                game_args.push(subst(s, &vars));
                            }
                        }
                    }
                }
            }
        }
    } else if let Some(legacy) = &pkg.minecraft_arguments {
        // Eski (<1.13) manifestlerde token yer tutucusu ${auth_session}'dir.
        for arg in legacy.split_whitespace() {
            let t = arg
                .replace("${auth_player_name}", &req.username)
                .replace("${version_name}", &req.version)
                .replace("${game_directory}", &game_dir.to_string_lossy())
                .replace("${assets_root}", &assets_root.to_string_lossy())
                .replace("${assets_index_name}", &pkg.asset_index.id)
                .replace("${auth_uuid}", &uuid)
                .replace("${auth_access_token}", &token)
                .replace("${auth_session}", &token)
                .replace("${user_properties}", "{}")
                .replace("${user_type}", &user_type)
                .replace("${version_type}", "release");
            game_args.push(t);
        }
    }

    // Komut: java <jvm> <mainClass> <game_args> (yeni formatta -cp jvm icinde gelir)
    let mut cmd_args = jvm.clone();
    if pkg.arguments.is_some() {
        // jvm listesi zaten -cp + classpath icerir (Mojang paketinden)
        cmd_args.push(pkg.main_class.clone());
    } else {
        cmd_args.push("-cp".to_string());
        cmd_args.push(classpath.clone());
        cmd_args.push(pkg.main_class.clone());
    }
    cmd_args.extend(game_args.clone());

    // Hizli sunucu katilmasi: --quickPlayMultiplayer 1.20+ surumlerde var.
    // ponytail: eski surumlerde sessizce yok sayilir (eski --server arg'i guvenilir degil).
    if let Some(server) = req.server.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if supports_quickplay(&req.version) {
            cmd_args.push("--quickPlayMultiplayer".into());
            cmd_args.push(server.to_string());
        }
    }

    let cmd_preview = mask_token(
        &format!(
            r#""{jp}" {args}"#,
            jp = java_path,
            args = cmd_args.join(" ")
        ),
        &token,
    );

    // Log dosyasi
    let log_file = logs_dir.join("fanet-launch.log");
    let log_path_str = log_file.to_string_lossy().to_string();
    let header = format!(
        "=== Fanet launch {} ===\nprofil={} version={} user={} uuid={}\njava={} ({})\ncmd={}\n\n",
        chrono_now(),
        req.profile_name,
        req.version,
        req.username,
        uuid,
        java_path,
        java_version,
        cmd_preview
    );
    let _ = fs::write(&log_file, header);

    let out_file = fs::File::create(logs_dir.join("mc-stdout.log"))
        .map_err(|e| format!("log dosyasi acilamadi: {e}"))?;
    let err_file = fs::File::create(logs_dir.join("mc-stderr.log"))
        .map_err(|e| format!("log dosyasi acilamadi: {e}"))?;

    let mut cmd = Command::new(&java_path);
    cmd.args(&cmd_args)
        .current_dir(&game_dir)
        .stdout(Stdio::from(out_file))
        .stderr(Stdio::from(err_file));
    // Windows'ta launcher kapaninca oyunun yasamasi icin detached baslat
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x00000008);
    }
    let child = cmd
        .spawn()
        .map_err(|e| format!("java calistirilamadi ({java_path}): {e}"))?;
    let pid = child.id();
    // pid dosyasina yaz (cift baslatma engeli + disaridan oldurme icin)
    let _ = fs::write(game_dir.join("last.pid"), pid.to_string());

    // Oyun monitörü: cikisi bekle — sure istatistigi, crash ipucu, Discord, bildirim.
    // (Arkaplan thread'i; launcher kapanirsa thread de olur, sorun degil.)
    let m_app = app.clone();
    let m_game_dir = game_dir.clone();
    let m_profile_id = req.profile_id.clone();
    let m_name = req.profile_name.clone();
    let m_version = req.version.clone();
    let start = chrono_now();
    std::thread::spawn(move || {
        monitor_game(m_app, m_game_dir, m_profile_id, m_name, m_version, child, start)
    });

    // Append: yukarida yazilan basligi (profil/java/cmd) ezme
    if let Ok(mut f) = fs::OpenOptions::new().append(true).create(true).open(&log_file) {
        use std::io::Write as _;
        let _ = writeln!(f, "pid={pid} baslatildi");
    }

    Ok(LaunchResult {
        pid,
        java_path,
        java_version,
        cmd_preview,
        game_dir: game_dir.to_string_lossy().to_string(),
        log_file: log_path_str,
    })
}

fn chrono_now() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// --quickPlayMultiplayer 1.20'de geldi; "1.20.4" / "1.21" tarzi surumleri es gec.
/// ponytail: snapshot ("24w13a") sayisal karsilastirmada buyuk cikar — modern snapshot zaten destekler.
fn supports_quickplay(version: &str) -> bool {
    let mut it = version.split('.');
    let major = it.next().and_then(|p| p.parse::<i32>().ok()).unwrap_or(0);
    let minor = it
        .next()
        .and_then(|p| {
            let digits: String = p.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse::<i32>().ok()
        })
        .unwrap_or(0);
    (major, minor) >= (1, 20)
}

/// Oyunun cikisini bekler; sureyi yazar, crash ipucu cikarir, Discord'u yonetir,
/// arayuze "game-exit" eventi gonderir. Thread icinde calisir.
fn monitor_game(
    app: tauri::AppHandle,
    game_dir: std::path::PathBuf,
    profile_id: String,
    profile_name: String,
    version: String,
    mut child: std::process::Child,
    start: i64,
) {
    use tauri::Emitter as _;
    use discord_rich_presence::DiscordIpc as _;

    // Discord Rich Presence: ayarlarda App ID yoksa (veya Discord kapaliysa) sessiz gec
    let settings = load_settings_silent(&app);
    let mut discord = discord_connect(&settings.discord_app_id, &profile_name, &version, start);

    let status = child.wait();
    let code = status.as_ref().ok().and_then(|s| s.code());
    let crashed = matches!(code, Some(c) if c != 0);
    let minutes = ((chrono_now() - start) / 60).max(0);

    if let Some(mut d) = discord.take() {
        let _ = d.clear_activity();
        let _ = d.close();
    }
    // Cift baslatma engelinin bayragini temizle
    let _ = fs::remove_file(game_dir.join("last.pid"));

    // Sure istatistigi profillere isle
    let mut updated = None;
    if let Ok(mut profiles) = crate::read_profiles(&app) {
        if let Some(p) = profiles.iter_mut().find(|p| p.id == profile_id) {
            p.play_minutes += minutes;
            p.last_played = Some(start);
            updated = Some(p.clone());
        }
        if updated.is_some() {
            let _ = crate::write_profiles(&app, &profiles);
        }
    }

    let crash = if crashed { crash_hint(&game_dir) } else { None };
    let _ = app.emit(
        "game-exit",
        GameExit {
            profile_id: profile_id.clone(),
            profile: updated,
            minutes,
            code,
            crash,
        },
    );
}

/// Crash gunlugunu tarayip Turkce ipucu anahtari dondurur (i18n'de metni var).
fn crash_hint(game_dir: &std::path::Path) -> Option<&'static str> {
    use std::io::{Read, Seek, SeekFrom};
    let mut text = String::new();
    let read_tail = |path: std::path::PathBuf, text: &mut String| {
        let Ok(mut f) = fs::File::open(&path) else { return };
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        let start = len.saturating_sub(64 * 1024);
        let _ = f.seek(SeekFrom::Start(start));
        let mut buf = Vec::new();
        if f.read_to_end(&mut buf).is_ok() {
            text.push_str(&String::from_utf8_lossy(&buf));
        }
    };
    read_tail(game_dir.join("logs/latest.log"), &mut text);
    read_tail(game_dir.join("mc-stderr.log"), &mut text);
    // JVM'in kendi crash dosyalari (hs_err_pid*)
    if let Ok(rd) = fs::read_dir(&game_dir) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with("hs_err_pid") {
                read_tail(e.path(), &mut text);
            }
        }
    }
    if text.contains("OutOfMemory") {
        return Some("oom");
    }
    if text.contains("Unsupported class file major version")
        || text.contains("compiled by a more recent version of the Java Runtime")
    {
        return Some("java");
    }
    if fs::read_dir(game_dir.join("crash-reports"))
        .map(|r| r.count() > 0)
        .unwrap_or(false)
        || text.contains("Crash report")
        || text.contains("Exception in thread")
    {
        return Some("crash");
    }
    Some("unknown")
}

/// Discord'a baglanir, "Minecraft oynuyor" durumunu ayarlar. Basarisizsa None.
fn discord_connect(
    app_id: &str,
    profile_name: &str,
    version: &str,
    start: i64,
) -> Option<discord_rich_presence::DiscordIpcClient> {
    use discord_rich_presence::{activity::Timestamps, DiscordIpc, DiscordIpcClient};
    if app_id.trim().is_empty() {
        return None;
    }
    let mut client = DiscordIpcClient::new(app_id.trim()).ok()?;
    if client.connect().is_err() {
        return None; // Discord calismiyor
    }
    let state = format!("{profile_name} ({version})");
    let act = discord_rich_presence::activity::Activity::new()
        .details("Minecraft oynuyor")
        .state(state.as_str())
        .timestamps(Timestamps::new().start(start * 1000));
    if client.set_activity(act).is_err() {
        return None;
    }
    Some(client)
}

#[cfg(test)]
mod tests {
    // Bilinen deger: offline sunucularda "Notch" = b50ad385-829d-3141-a216-7e7d7539ba7f
    #[test]
    fn offline_uuid_authlib_uyumlu() {
        assert_eq!(
            super::offline_uuid("Notch"),
            "b50ad385-829d-3141-a216-7e7d7539ba7f"
        );
    }

    #[test]
    fn token_masked() {
        let secret = "abcdef123456";
        let cmd = format!("java --token {secret} --user x");
        assert!(!super::mask_token(&cmd, secret).contains(secret));
        assert!(super::mask_token(&cmd, secret).contains("***"));
        // Kisa offline token aynen kalir
        assert_eq!(super::mask_token(&cmd, "0"), cmd);
    }

    #[test]
    fn loader_versions() {
        assert!(super::is_valid_loader_version("fabric-loader-0.16.10-1.21.4"));
        assert!(super::is_valid_loader_version("1.20.1-forge-47.2.0"));
        assert!(!super::is_valid_loader_version("../../x"));
        assert!(!super::is_valid_loader_version("C:\\x"));
        assert!(!super::is_valid_loader_version(""));
    }
}
