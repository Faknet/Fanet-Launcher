use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

// ---------- Yerel Paper sunucusu (Faz 1: kur / baslat / durdur / konsol) ----------

/// Calisan sunucularin stdin'leri (durdurma icin `stop` yazilir).
pub struct ServerState {
    pub stdins: Mutex<HashMap<String, std::process::ChildStdin>>,
}

impl Default for ServerState {
    fn default() -> Self {
        Self {
            stdins: Mutex::new(HashMap::new()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameServer {
    pub id: String,
    pub name: String,
    pub version: String,
    /// paper | vanilla | fabric | forge (bos = eski kayit = paper)
    #[serde(default)]
    pub kind: String,
    /// Ozel baslatma argumanlari (forge unix_args; bos = klasik `-jar server.jar`)
    #[serde(default)]
    pub launch_args: Vec<String>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default = "default_ram")]
    pub ram_mb: u64,
    #[serde(default = "default_cpu")]
    pub cpu: u32,
    #[serde(default)]
    pub motd: String,
    #[serde(default = "default_max_players")]
    pub max_players: u32,
    #[serde(default = "default_true")]
    pub online_mode: bool,
    #[serde(default = "default_difficulty")]
    pub difficulty: String,
    #[serde(default = "default_gamemode")]
    pub gamemode: String,
    #[serde(default = "default_true")]
    pub pvp: bool,
    #[serde(default = "default_view_distance")]
    pub view_distance: u32,
}

fn default_ram() -> u64 {
    2048
}
fn default_cpu() -> u32 {
    2
}
fn default_max_players() -> u32 {
    20
}
fn default_true() -> bool {
    true
}
fn default_difficulty() -> String {
    "normal".into()
}
fn default_gamemode() -> String {
    "survival".into()
}
fn default_view_distance() -> u32 {
    10
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ServerOpts {
    #[serde(default = "default_ram")]
    pub ram_mb: u64,
    #[serde(default = "default_cpu")]
    pub cpu: u32,
    #[serde(default)]
    pub motd: String,
    #[serde(default = "default_max_players")]
    pub max_players: u32,
    #[serde(default = "default_true")]
    pub online_mode: bool,
    #[serde(default = "default_difficulty")]
    pub difficulty: String,
    #[serde(default = "default_gamemode")]
    pub gamemode: String,
    #[serde(default = "default_true")]
    pub pvp: bool,
    #[serde(default = "default_view_distance")]
    pub view_distance: u32,
    /// 64x64'e cevrilecek ikon baytı (PNG/JPG)
    #[serde(default)]
    pub icon: Option<Vec<u8>>,
}

fn server_kind(s: &GameServer) -> &str {
    if s.kind.is_empty() {
        "paper"
    } else {
        &s.kind
    }
}

fn servers_root(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(crate::minecraft::fanet_root(app)?.join("servers"))
}

fn servers_meta(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(servers_root(app)?.join("servers.json"))
}

fn now_secs() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Sistemin toplam RAM miktarini MB cinsinden dondurur (GB'a yuvarli, en az 1024 MB).
#[tauri::command]
pub fn system_memory_mb() -> u64 {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    let total_mb = sys.total_memory() / 1024 / 1024;
    let gb = ((total_mb as f64) / 1024.0).round().max(1.0) as u64;
    gb * 1024
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ServerStats {
    pub running: bool,
    pub ram_mb: Option<u64>,
    pub cpu: Option<f32>,
    pub players: Option<i64>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ServerOverview {
    pub server: GameServer,
    pub running: bool,
    pub installed: bool,
    pub eula: bool,
    pub address: String,
    pub icon: Option<String>,
    pub stats: ServerStats,
}

fn read_players_tail(log_path: &std::path::Path) -> Option<i64> {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let mut f = fs::File::open(log_path).ok()?;
    let len = f.metadata().ok()?.len();
    let tail = len.min(64 * 1024);
    if len > tail {
        let _ = f.seek(SeekFrom::End(-(tail as i64)));
    }
    let mut raw = Vec::with_capacity(tail as usize);
    f.read_to_end(&mut raw).ok()?;
    let text = String::from_utf8_lossy(&raw);
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(500);
    let mut n: i64 = 0;
    for l in &lines[start..] {
        if l.contains("joined the game") {
            n += 1;
        } else if l.contains("left the game") {
            n -= 1;
        }
    }
    Some(n.max(0))
}

fn read_address_dir(dir: &std::path::Path) -> String {
    let mut port = "25565".to_string();
    if let Ok(raw) = fs::read_to_string(dir.join("server.properties")) {
        for line in raw.lines() {
            let t = line.trim();
            if let Some(v) = t.strip_prefix("server-port=") {
                let v = v.trim();
                if !v.is_empty() && v.chars().all(|c| c.is_ascii_digit()) {
                    port = v.to_string();
                }
                break;
            }
        }
    }
    format!("localhost:{port}")
}

fn read_icon_dir(dir: &std::path::Path) -> Option<String> {
    use base64::Engine as _;
    let path = dir.join("server-icon.png");
    if !path.is_file() {
        return None;
    }
    let bytes = fs::read(&path).ok()?;
    if bytes.is_empty() || bytes.len() > 2 * 1024 * 1024 {
        return None;
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:image/png;base64,{b64}"))
}

/// Tek IPC'de tum sunucu kart ozetleri (ikon, adres, kurulum, EULA, canli durum).
#[tauri::command]
pub async fn list_servers_overview(app: tauri::AppHandle) -> Result<Vec<ServerOverview>, String> {
    tokio::task::spawn_blocking(move || {
        let servers = read_servers(&app)?;
        let mut pids: Vec<(usize, sysinfo::Pid)> = Vec::new();
        let mut out = Vec::with_capacity(servers.len());

        for (idx, s) in servers.into_iter().enumerate() {
            let dir = server_dir(&app, &s.id)?;
            let pid: Option<u32> = fs::read_to_string(dir.join("last.pid"))
                .ok()
                .and_then(|r| r.trim().parse().ok());
            let running = pid.is_some_and(crate::launcher::is_pid_alive);
            if running {
                if let Some(p) = pid {
                    pids.push((idx, sysinfo::Pid::from_u32(p)));
                }
            }
            let installed = dir.join("server.jar").is_file();
            let eula = fs::read_to_string(dir.join("eula.txt"))
                .map(|raw| raw.lines().any(|l| l.trim() == "eula=true"))
                .unwrap_or(false);
            let address = read_address_dir(&dir);
            let icon = read_icon_dir(&dir);
            let players = read_players_tail(&dir.join("server.log"));
            out.push(ServerOverview {
                server: s,
                running,
                installed,
                eula,
                address,
                icon,
                stats: ServerStats {
                    running,
                    ram_mb: None,
                    cpu: None,
                    players,
                },
            });
        }

        if !pids.is_empty() {
            let pid_list: Vec<sysinfo::Pid> = pids.iter().map(|(_, p)| *p).collect();
            let mut sys = sysinfo::System::new();
            sys.refresh_processes_specifics(
                sysinfo::ProcessesToUpdate::Some(&pid_list),
                true,
                sysinfo::ProcessRefreshKind::nothing().with_memory(),
            );
            for (idx, spid) in pids {
                if let Some(p) = sys.process(spid) {
                    out[idx].stats.ram_mb = Some(p.memory() / 1024 / 1024);
                }
            }
        }

        Ok(out)
    })
    .await
    .map_err(|e| format!("sunucular okunamadi: {e}"))?
}

/// Canli istatistik: RAM/CPU (isletim sisteminden) + oyuncu sayisi (log kuyrugu, best-effort).
#[tauri::command]
pub async fn server_stats(app: tauri::AppHandle, id: String) -> Result<ServerStats, String> {
    let dir = server_dir(&app, &id)?;
    let pid: Option<u32> = fs::read_to_string(dir.join("last.pid"))
        .ok()
        .and_then(|r| r.trim().parse().ok());
    let running = pid.is_some_and(crate::launcher::is_pid_alive);
    let mut ram_mb = None;
    let mut cpu = None;
    if running {
        if let Some(pid) = pid {
            let spid = sysinfo::Pid::from_u32(pid);
            let mut sys = sysinfo::System::new();
            sys.refresh_processes_specifics(
                sysinfo::ProcessesToUpdate::Some(&[spid]),
                true,
                sysinfo::ProcessRefreshKind::nothing().with_memory().with_cpu(),
            );
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            sys.refresh_processes_specifics(
                sysinfo::ProcessesToUpdate::Some(&[spid]),
                true,
                sysinfo::ProcessRefreshKind::nothing().with_memory().with_cpu(),
            );
            if let Some(p) = sys.process(spid) {
                ram_mb = Some(p.memory() / 1024 / 1024);
                let c = p.cpu_usage();
                if c > 0.0 {
                    cpu = Some((c * 10.0).round() / 10.0);
                }
            }
        }
    }
    let players = read_players_tail(&dir.join("server.log"));
    Ok(ServerStats {
        running,
        ram_mb,
        cpu,
        players,
    })
}

fn read_servers(app: &tauri::AppHandle) -> Result<Vec<GameServer>, String> {
    let file = servers_meta(app)?;
    if !file.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(&file).map_err(|e| format!("okunamadi: {e}"))?;
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(&raw).map_err(|e| format!("json bozuk: {e}"))
}

fn write_servers(app: &tauri::AppHandle, servers: &[GameServer]) -> Result<(), String> {
    let file = servers_meta(app)?;
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
    }
    let raw = serde_json::to_string_pretty(servers).map_err(|e| format!("json yazilamadi: {e}"))?;
    let tmp = file.with_extension("json.tmp");
    fs::write(&tmp, raw).map_err(|e| format!("dosya yazilamadi: {e}"))?;
    fs::rename(&tmp, &file).map_err(|e| format!("dosya tasinamadi: {e}"))?;
    Ok(())
}

fn server_dir(app: &tauri::AppHandle, id: &str) -> Result<PathBuf, String> {
    if id.is_empty()
        || id.len() > 64
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("gecersiz sunucu".into());
    }
    Ok(servers_root(app)?.join(id))
}

#[tauri::command]
pub fn list_servers(app: tauri::AppHandle) -> Result<Vec<GameServer>, String> {
    read_servers(&app)
}

#[tauri::command]
pub fn create_server(
    app: tauri::AppHandle,
    name: String,
    version: String,
    kind: Option<String>,
    opts: Option<ServerOpts>,
) -> Result<GameServer, String> {
    let name = name.trim().to_string();
    if name.is_empty() || name.chars().count() > 32 {
        return Err("sunucu adi 1-32 karakter olmali".into());
    }
    if !crate::minecraft::is_valid_version(&version) {
        return Err("gecersiz surum".into());
    }
    let kind = match kind.as_deref().unwrap_or("paper") {
        "vanilla" | "fabric" | "forge" | "paper" => kind.unwrap_or_else(|| "paper".into()),
        _ => return Err("gecersiz tur (paper/vanilla/fabric/forge)".into()),
    };
    let o = opts.unwrap_or_default();
    let ram_mb = o.ram_mb.clamp(512, 131072);
    let cpu = o.cpu.clamp(1, 64);
    let max_players = o.max_players.clamp(1, 1000);
    let view_distance = o.view_distance.clamp(2, 32);
    let mut servers = read_servers(&app)?;
    if servers.iter().any(|s| s.name.eq_ignore_ascii_case(&name)) {
        return Err("bu isimde sunucu zaten var".into());
    }
    let s = GameServer {
        id: uuid::Uuid::new_v4().to_string(),
        name,
        version,
        kind,
        launch_args: Vec::new(),
        created_at: now_secs(),
        ram_mb,
        cpu,
        motd: o.motd.trim().chars().take(64).collect(),
        max_players,
        online_mode: o.online_mode,
        difficulty: o.difficulty,
        gamemode: o.gamemode,
        pvp: o.pvp,
        view_distance,
    };
    fs::create_dir_all(server_dir(&app, &s.id)?)
        .map_err(|e| format!("klasor olusturulamadi: {e}"))?;
    if let Some(icon_bytes) = o.icon {
        let png = normalize_icon(&icon_bytes)?;
        fs::write(server_dir(&app, &s.id)?.join("server-icon.png"), png)
            .map_err(|e| format!("ikon kaydedilemedi: {e}"))?;
    }
    servers.push(s.clone());
    write_servers(&app, &servers)?;
    Ok(s)
}

#[derive(Deserialize)]
struct FillBuild {
    #[serde(default)]
    downloads: HashMap<String, FillDownload>,
}

#[derive(Deserialize)]
struct FillDownload {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    checksums: HashMap<String, String>,
}

/// server.properties icin tek satirlik temiz metin (satir enjeksiyonu engeli).
fn clean_motd(raw: &str) -> String {
    raw.lines()
        .next()
        .unwrap_or("")
        .trim()
        .replace('=', "-")
        .chars()
        .take(64)
        .collect()
}

/// Allowlist disi degeri varsayilana dusurur.
fn sanitize_choice<'a>(v: &str, allowed: &[&'a str], fallback: &'a str) -> String {
    let low = v.trim().to_lowercase();
    if allowed.contains(&low.as_str()) {
        low
    } else {
        fallback.to_string()
    }
}

/// server.properties dosyasini sihirbaz secimlerinden yazar.
fn write_server_properties(dir: &std::path::Path, s: &GameServer) -> Result<(), String> {
    let motd = clean_motd(&s.motd);
    let motd = if motd.is_empty() { "Fanet Sunucusu".into() } else { motd };
    let difficulty = sanitize_choice(&s.difficulty, &["peaceful", "easy", "normal", "hard"], "normal");
    let gamemode = sanitize_choice(
        &s.gamemode,
        &["survival", "creative", "adventure", "spectator"],
        "survival",
    );
    let text = format!(
        "# Fanet tarafindan olusturuldu\nmotd={motd}\nmax-players={}\n\
         online-mode={}\ndifficulty={difficulty}\ngamemode={gamemode}\npvp={}\n\
         view-distance={}\nserver-port=25565\n",
        s.max_players,
        s.online_mode,
        s.pvp,
        s.view_distance,
    );
    fs::write(dir.join("server.properties"), text)
        .map_err(|e| format!("dosya yazilamadi: {e}"))?;
    Ok(())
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

fn sha256_of(path: &PathBuf) -> Option<String> {
    use sha2::Digest as _;
    use std::io::Read as _;
    let mut f = fs::File::open(path).ok()?;
    let mut h = sha2::Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(to_hex(&h.finalize()))
}

/// Sunucu cekirdegini indirir (tura gore Paper/Vanilla/Fabric/Forge).
#[tauri::command]
pub async fn download_server(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let mut servers = read_servers(&app)?;
    let pos = servers
        .iter()
        .position(|s| s.id == id)
        .ok_or("sunucu bulunamadi")?;
    if !crate::minecraft::is_valid_version(&servers[pos].version) {
        return Err("gecersiz surum".into());
    }
    let kind = server_kind(&servers[pos]).to_string();
    match kind.as_str() {
        "vanilla" => download_vanilla(&app, &mut servers[pos]).await?,
        "fabric" => download_fabric(&app, &mut servers[pos]).await?,
        "forge" => download_forge(&app, &mut servers[pos]).await?,
        _ => download_paper(&app, &mut servers[pos]).await?,
    }
    write_servers(&app, &servers)?;
    let dir = server_dir(&app, &servers[pos].id)?;
    write_server_properties(&dir, &servers[pos])?;
    // Ilk kurulumda eula=false yaz (UI onayi olmadan baslamaz)
    let eula = server_dir(&app, &servers[pos].id)?.join("eula.txt");
    if !eula.exists() {
        let _ = fs::write(&eula, "# EULA onayi icin uygulamadan onaylayin\n# https://aka.ms/MinecraftEULA\neula=false\n");
    }
    Ok(())
}

/// Baslatma RAM argumanlari: min = yari (en az 512), max = secilen.
fn jvm_ram_args(ram_mb: u64) -> (String, String) {
    let max = ram_mb.max(512);
    let min = (max / 2).max(512);
    (format!("-Xms{min}M"), format!("-Xmx{max}M"))
}

/// Ikonu 64x64 PNG'ye cevirir (piksel gorunum icin Nearest).
fn normalize_icon(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() > 2 * 1024 * 1024 {
        return Err("dosya cok buyuk (2 MB sinir)".into());
    }
    let img = image::load_from_memory(bytes).map_err(|_| "gecersiz resim".to_string())?;
    let img = img.resize_exact(64, 64, image::imageops::FilterType::Nearest);
    let mut out = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .map_err(|e| format!("kodlanamadi: {e}"))?;
    Ok(out)
}

/// Sunucunun server-icon.png dosyasini data URI olarak dondurur (yoksa None).
#[tauri::command]
pub fn server_icon(app: tauri::AppHandle, id: String) -> Result<Option<String>, String> {
    let dir = server_dir(&app, &id)?;
    Ok(read_icon_dir(&dir))
}

/// Sunucu ikonu secer (64x64'e cevrilir, server-icon.png yazilir).
#[tauri::command]
pub async fn pick_server_icon(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let dir = server_dir(&app, &id)?;
    if !dir.is_dir() {
        return Err("sunucu bulunamadi".into());
    }
    let picked = tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .add_filter("Resim (.png, .jpg)", &["png", "jpg", "jpeg"])
            .pick_file()
    })
    .await
    .map_err(|e| format!("dosya secme acilamadi: {e}"))?;
    let Some(path) = picked else {
        return Err("iptal".into());
    };
    let bytes = fs::read(&path).map_err(|e| format!("dosya okunamadi: {e}"))?;
    let png = normalize_icon(&bytes)?;
    fs::write(dir.join("server-icon.png"), png).map_err(|e| format!("kaydedilemedi: {e}"))?;
    Ok(())
}

/// .part dosyasini dogrula ve server.jar yap (basarisizsa eski jar korunur).
fn promote_jar(dir: &PathBuf, sha256: Option<&str>) -> Result<(), String> {
    let part = dir.join("server.jar.part");
    if let Some(want) = sha256 {
        let got = sha256_of(&part).unwrap_or_default();
        if got != want.to_lowercase() {
            let _ = fs::remove_file(&part);
            return Err("cekirdek SHA256 uyusmuyor".into());
        }
    }
    fs::rename(&part, dir.join("server.jar")).map_err(|e| format!("tasinamadi: {e}"))?;
    Ok(())
}

/// Paper: Fill v3'ten son kararli build (eski surumler dahil). SHA256 dogrulamali.
async fn download_paper(app: &tauri::AppHandle, s: &mut GameServer) -> Result<(), String> {
    let dir = server_dir(app, &s.id)?;
    let b: FillBuild = crate::minecraft::http()
        .get(format!(
            "https://fill.papermc.io/v3/projects/paper/versions/{}/builds/latest",
            s.version
        ))
        .send()
        .await
        .map_err(|e| format!("build alinamadi: {e}"))?
        .error_for_status()
        .map_err(|_| format!("PAPER_YOK:{} icin Paper yok. Vanilla secenegi var.", s.version))?
        .json()
        .await
        .map_err(|e| format!("cevap cozulemedi: {e}"))?;
    let dl = b
        .downloads
        .get("server:default")
        .ok_or("indirme bilgisi yok")?;
    let jar = dl.name.clone().unwrap_or_default();
    if jar.is_empty() || jar.contains('/') || jar.contains('\\') || jar.contains("..") {
        return Err("gecersiz dosya adi".into());
    }
    let url = dl.url.clone().filter(|u| !u.is_empty()).ok_or("indirme adresi yok")?;
    let part = dir.join("server.jar.part");
    let _ = fs::remove_file(&part);
    crate::minecraft::dl_retry(&url, &part).await?;
    promote_jar(&dir, dl.checksums.get("sha256").map(|s| s.as_str()))?;
    s.launch_args.clear();
    Ok(())
}

/// Vanilla: Mojang sunucu jar'i (manifestteki SHA1 ile dogrulamali).
async fn download_vanilla(app: &tauri::AppHandle, s: &mut GameServer) -> Result<(), String> {
    let dir = server_dir(app, &s.id)?;
    let manifest = crate::minecraft::resolve_version(s.version.clone()).await?;
    let pkg = crate::minecraft::fetch_package(&manifest.url).await?;
    if pkg.downloads.server.url.is_empty() {
        return Err("bu surumde sunucu jar'i yok".into());
    }
    let part = dir.join("server.jar.part");
    let _ = fs::remove_file(&part);
    crate::minecraft::dl_retry(&pkg.downloads.server.url, &part).await?;
    if !pkg.downloads.server.sha1.is_empty() {
        let got = crate::minecraft::sha1_of(&part).unwrap_or_default();
        if got != pkg.downloads.server.sha1 {
            let _ = fs::remove_file(&part);
            return Err("sunucu SHA1 uyusmuyor".into());
        }
    }
    fs::rename(&part, dir.join("server.jar")).map_err(|e| format!("tasinamadi: {e}"))?;
    s.launch_args.clear();
    Ok(())
}

/// Fabric: meta'dan hazir sunucu jar'i (stabil yukleyiciyle).
async fn download_fabric(app: &tauri::AppHandle, s: &mut GameServer) -> Result<(), String> {
    #[derive(serde::Deserialize)]
    struct FabricLoader {
        #[serde(default)]
        version: Option<String>,
        #[serde(default)]
        stable: Option<bool>,
    }
    let loaders: Vec<FabricLoader> = crate::minecraft::http()
        .get(format!(
            "https://meta.fabricmc.net/v2/versions/loader/{}",
            s.version
        ))
        .send()
        .await
        .map_err(|e| format!("fabric surumleri alinamadi: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP {e} (bu surumde Fabric yok)"))?
        .json()
        .await
        .map_err(|e| format!("cevap cozulemedi: {e}"))?;
    let ver = loaders
        .iter()
        .find(|e| e.stable == Some(true))
        .or_else(|| loaders.first())
        .and_then(|e| e.version.clone())
        .ok_or("fabric yukleyici yok")?;
    let url = format!(
        "https://meta.fabricmc.net/v2/versions/loader/{}/{ver}/server/jar",
        s.version
    );
    let dir = server_dir(app, &s.id)?;
    let part = dir.join("server.jar.part");
    let _ = fs::remove_file(&part);
    crate::minecraft::dl_retry(&url, &part).await?;
    fs::rename(&part, dir.join("server.jar")).map_err(|e| format!("tasinamadi: {e}"))?;
    s.launch_args.clear();
    Ok(())
}

/// Forge: installer ile sunucu kurulumu + unix_args ile baslatma bilgileri.
async fn download_forge(app: &tauri::AppHandle, s: &mut GameServer) -> Result<(), String> {
    let root = crate::minecraft::fanet_root(app)?;
    let dir = server_dir(app, &s.id)?;
    // Onerilen forge surumu
    let promos: serde_json::Value = crate::minecraft::http()
        .get("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json")
        .send()
        .await
        .map_err(|e| format!("forge surumleri alinamadi: {e}"))?
        .error_for_status()
        .map_err(|e| format!("forge surumleri alinamadi: {e}"))?
        .json()
        .await
        .map_err(|e| format!("forge cevabi bozuk: {e}"))?;
    let forge_ver = promos
        .get("promos")
        .and_then(|p| {
            p.get(format!("{}-recommended", s.version))
                .or_else(|| p.get(format!("{}-latest", s.version)))
        })
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("{} icin forge yok", s.version))?
        .to_string();
    let tmp = root.join("tmp");
    fs::create_dir_all(&tmp).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
    let installer = tmp.join(format!("forge-{}-server-installer.jar", s.version));
    let url = format!(
        "https://maven.minecraftforge.net/net/minecraftforge/forge/{}-{forge_ver}/forge-{}-{forge_ver}-installer.jar",
        s.version, s.version
    );
    crate::minecraft::dl_retry(&url, &installer).await?;
    let javas = crate::java::detect_java().await;
    let java = crate::java::pick_java_for_minecraft(&s.version, &javas).map_err(|required| {
        format!("forge installer icin Java {required}+ gerekli.")
    })?;
    let out = tokio::time::timeout(std::time::Duration::from_secs(600), async {
        tokio::process::Command::new(&java.path)
            .arg("-jar")
            .arg(&installer)
            .arg("--installServer")
            .arg(&dir)
            .output()
            .await
    })
    .await
    .map_err(|_| "forge kurulumu 10 dakikada bitmedi".to_string())?
    .map_err(|e| format!("forge installer calistirilamadi: {e}"))?;
    let _ = fs::remove_file(&installer);
    if !out.status.success() {
        let tail = String::from_utf8_lossy(&out.stderr).to_string();
        let tail: String = tail.lines().rev().take(3).collect::<Vec<_>>().join(" | ");
        return Err(format!("forge installer basarisiz: {tail}"));
    }
    // Baslatma: libraries altindaki unix_args.txt'yi @dosya ile gec
    let mut args_file = None;
    let libs = dir.join("libraries");
    let mut stack = vec![libs.clone()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.file_name().is_some_and(|n| n == "unix_args.txt") {
                args_file = Some(p);
                break;
            }
        }
        if args_file.is_some() {
            break;
        }
    }
    let args_file = args_file.ok_or("unix_args.txt bulunamadi")?;
    s.launch_args = vec![
        "@user_jvm_args.txt".into(),
        format!("@{}", args_file.to_string_lossy().replace('\\', "/")),
        "nogui".into(),
    ];
    Ok(())
}

/// Sunucu turunu degistirir (baslatma argumanlari sifirlanir).
#[tauri::command]
pub fn set_server_kind(
    app: tauri::AppHandle,
    id: String,
    kind: String,
) -> Result<(), String> {
    let kind = match kind.as_str() {
        "vanilla" | "fabric" | "forge" | "paper" => kind,
        _ => return Err("gecersiz tur".into()),
    };
    let mut servers = read_servers(&app)?;
    let pos = servers
        .iter()
        .position(|s| s.id == id)
        .ok_or("sunucu bulunamadi")?;
    servers[pos].kind = kind;
    servers[pos].launch_args.clear();
    write_servers(&app, &servers)?;
    Ok(())
}

/// Cekirdek inmis mi?
#[tauri::command]
pub fn server_installed(app: tauri::AppHandle, id: String) -> Result<bool, String> {
    Ok(server_dir(&app, &id)?.join("server.jar").is_file())
}

/// EULA durumunu okur / yazar.
#[tauri::command]
pub fn server_eula(app: tauri::AppHandle, id: String) -> Result<bool, String> {
    let raw = fs::read_to_string(server_dir(&app, &id)?.join("eula.txt")).unwrap_or_default();
    Ok(raw.lines().any(|l| l.trim() == "eula=true"))
}

#[tauri::command]
pub fn set_server_eula(
    app: tauri::AppHandle,
    id: String,
    accept: bool,
) -> Result<(), String> {
    let dir = server_dir(&app, &id)?;
    if !dir.is_dir() {
        return Err("sunucu bulunamadi".into());
    }
    fs::write(
        dir.join("eula.txt"),
        format!(
            "# https://aka.ms/MinecraftEULA\neula={}\n",
            if accept { "true" } else { "false" }
        ),
    )
    .map_err(|e| format!("yazilamadi: {e}"))?;
    Ok(())
}

/// Sunucu calisiyor mu?
#[tauri::command]
pub fn server_running(app: tauri::AppHandle, id: String) -> Result<bool, String> {
    let dir = server_dir(&app, &id)?;
    let pid: Option<u32> = fs::read_to_string(dir.join("last.pid"))
        .ok()
        .and_then(|r| r.trim().parse().ok());
    Ok(pid.is_some_and(crate::launcher::is_pid_alive))
}

/// Sunucuyu baslatir. Konsol ciktisi server.log'a + `server-log` eventine akar.
#[tauri::command]
pub async fn start_server(
    app: tauri::AppHandle,
    state: tauri::State<'_, ServerState>,
    id: String,
) -> Result<(), String> {
    start_inner(&app, &state, &id).await
}

async fn start_inner(
    app: &tauri::AppHandle,
    state: &ServerState,
    id: &str,
) -> Result<(), String> {
    use tauri::Emitter as _;

    let servers = read_servers(&app)?;
    let s = servers
        .iter()
        .find(|s| s.id == id)
        .ok_or("sunucu bulunamadi")?
        .clone();
    let dir = server_dir(&app, &s.id)?;
    let jar = dir.join("server.jar");
    if !jar.is_file() {
        return Err("cekirdek inmemis (once indir)".into());
    }
    if !server_eula(app.clone(), s.id.clone())? {
        return Err("once EULA'yi onaylayin".into());
    }
    if server_running(app.clone(), s.id.clone())? {
        return Err("sunucu zaten calisiyor".into());
    }
    // Java: oyuncu ile ayni kural
    let java = crate::java::ensure_java_for(&app, &s.version)
        .await
        .map_err(|e| format!("Java hazirlanamadi: {e}"))?;
    let log_path = dir.join("server.log");
    let log_file = fs::File::create(&log_path).map_err(|e| format!("log acilamadi: {e}"))?;
    let mut cmd = std::process::Command::new(&java.path);
    let (xms, xmx) = jvm_ram_args(s.ram_mb);
    if s.launch_args.is_empty() {
        cmd.args([xms, xmx, "-jar".into(), "server.jar".into(), "nogui".into()]);
    } else {
        // Forge: installer'in urettigi arguman dosyalari
        cmd.args([xms, xmx]).args(&s.launch_args);
    }
    cmd.current_dir(&dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x00000008);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("sunucu baslatilamadi: {e}"))?;
    let pid = child.id();
    let _ = fs::write(dir.join("last.pid"), pid.to_string());
    let stdin = child.stdin.take();
    if let Some(stdin) = stdin {
        state.stdins.lock().map_err(|_| "kilit alinamadi")?.insert(s.id.clone(), stdin);
    }
    // Cikti pompasi: dosyaya yaz + UI'a event (stdout/stderr AYRI thread —
    // tek threadde sirayla okumak pipe acikken bloklanir, canli akis olurdu)
    let app_ev = app.clone();
    let sid = s.id.clone();
    let mut out = child.stdout.take();
    let mut err = child.stderr.take();
    if let Some(o) = out.take() {
        let a = app_ev.clone();
        let id = sid.clone();
        let lp = dir.join("server.log");
        std::thread::spawn(move || pump_stream(o, a, id, lp));
    }
    if let Some(e) = err.take() {
        let a = app_ev.clone();
        let id = sid.clone();
        let lp = dir.join("server.log");
        std::thread::spawn(move || pump_stream(e, a, id, lp));
    }
    // Child'i thread'e devret (monitor cikisi bekler — drop EDILMEMELI)
    std::thread::spawn(move || {
        let _ = child.wait();
        let _ = app_ev.emit("server-exit", sid.clone());
        let _ = fs::remove_file(dir.join("last.pid"));
    });
    drop(log_file);
    Ok(())
}

/// Tek akisi satir satir dosyaya + event'e pompar.
fn pump_stream<R>(stream: R, app: tauri::AppHandle, sid: String, logpath: PathBuf)
where
    R: std::io::Read + Send + 'static,
{
    use std::io::{BufRead as _, BufReader, Write as _};
    use tauri::Emitter as _;
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&logpath)
        .ok();
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        if let Some(f) = log.as_mut() {
            let _ = writeln!(f, "{line}");
        }
        let _ = app.emit("server-log", (sid.clone(), line));
    }
}

/// Konsola tek satir komut yazar (`stop` dahil hepsi buradan gecer).
fn write_stdin(state: &ServerState, id: &str, line: &str) -> Result<(), String> {
    use std::io::Write as _;
    // Cok satirli girdi tek satira iner (komut enjeksiyonu degil, konsol satiri)
    let line = line.lines().next().unwrap_or("").trim();
    if line.is_empty() || line.len() > 256 {
        return Err("gecersiz komut".into());
    }
    let mut map = state.stdins.lock().map_err(|_| "kilit alinamadi")?;
    let Some(stdin) = map.get_mut(id) else {
        return Err("sunucu calismiyor (veya yeniden baslatildi)".into());
    };
    writeln!(stdin, "{line}").map_err(|e| format!("gonderilemedi: {e}"))?;
    Ok(())
}

/// Sunucuyu kibarca durdurur (konsola `stop` yazar).
#[tauri::command]
pub fn stop_server(
    app: tauri::AppHandle,
    state: tauri::State<'_, ServerState>,
    id: String,
) -> Result<(), String> {
    server_dir(&app, &id)?;
    write_stdin(&state, &id, "stop")
}

/// Konsola komut gonderir (op yetkisiyle calisir — guvenmedigin komutu yazma).
#[tauri::command]
pub fn server_command(
    app: tauri::AppHandle,
    state: tauri::State<'_, ServerState>,
    id: String,
    cmd: String,
) -> Result<(), String> {
    server_dir(&app, &id)?;
    write_stdin(&state, &id, &cmd)
}

/// Yeniden baslatir: durdur, pid olene dek bekle (20 sn), baslat.
#[tauri::command]
pub async fn restart_server(
    app: tauri::AppHandle,
    state: tauri::State<'_, ServerState>,
    id: String,
) -> Result<(), String> {
    server_dir(&app, &id)?;
    if server_running(app.clone(), id.clone()).unwrap_or(false) {
        let _ = write_stdin(&state, &id, "stop");
        for _ in 0..40 {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            if !server_running(app.clone(), id.clone()).unwrap_or(true) {
                break;
            }
        }
        if server_running(app.clone(), id.clone()).unwrap_or(true) {
            return Err("sunucu kapanmadi (20 sn)".into());
        }
    }
    start_inner(&app, &state, &id).await
}

/// Baglanti adresi (server.properties'ten port, varsayilan 25565).
#[tauri::command]
pub fn server_address(app: tauri::AppHandle, id: String) -> Result<String, String> {
    let dir = server_dir(&app, &id)?;
    Ok(read_address_dir(&dir))
}

/// Konsol kuyrugu (son 200 satir).
#[tauri::command]
pub fn read_server_log(app: tauri::AppHandle, id: String) -> Result<String, String> {
    let raw = fs::read(server_dir(&app, &id)?.join("server.log"))
        .map_err(|_| "log yok (sunucu henuz calismadi)".to_string())?;
    let text = String::from_utf8_lossy(&raw).to_string();
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(200);
    Ok(lines[start..].join("\n"))
}

/// Sunucuyu klasoruyle siler (calisiyorsa once durdurmaya calisir).
#[tauri::command]
pub fn delete_server(
    app: tauri::AppHandle,
    state: tauri::State<'_, ServerState>,
    id: String,
) -> Result<(), String> {
    let dir = server_dir(&app, &id)?;
    if server_running(app.clone(), id.clone()).unwrap_or(false) {
        let _ = stop_server(app.clone(), state, id.clone());
        return Err("sunucu calisiyor — once durdurun".into());
    }
    let mut servers = read_servers(&app)?;
    servers.retain(|s| s.id != id);
    write_servers(&app, &servers)?;
    if dir.is_dir() {
        fs::remove_dir_all(&dir).map_err(|e| format!("silinemedi: {e}"))?;
    }
    Ok(())
}

// ---------- Dosya yoneticisi (sunucu klasorune hapis) ----------

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ServerFile {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

/// Sunucu klasoru icindeki bagil yolu coz (disari tasma ret).
fn server_path(app: &tauri::AppHandle, id: &str, rel: &str) -> Result<PathBuf, String> {
    let base = server_dir(app, id)?;
    let rel = rel.trim().trim_matches('/').to_string();
    if rel.is_empty() {
        return Ok(base);
    }
    let p = std::path::Path::new(&rel);
    if p.is_absolute()
        || p.components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err("gecersiz yol".into());
    }
    Ok(base.join(p))
}

const EDITABLE_EXT: &[&str] = &["log", "txt", "properties", "json", "yml", "yaml"];

#[tauri::command]
pub fn server_files(
    app: tauri::AppHandle,
    id: String,
    path: String,
) -> Result<Vec<ServerFile>, String> {
    let dir = server_path(&app, &id, &path)?;
    if !dir.is_dir() {
        return Err("klasor bulunamadi".into());
    }
    let mut out = Vec::new();
    let rd = fs::read_dir(&dir).map_err(|e| format!("klasor okunamadi: {e}"))?;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let meta = e.metadata().ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        out.push(ServerFile {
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

#[tauri::command]
pub fn server_read_file(
    app: tauri::AppHandle,
    id: String,
    path: String,
) -> Result<String, String> {
    let p = server_path(&app, &id, &path)?;
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_default();
    if !EDITABLE_EXT.contains(&ext.as_str()) {
        return Err("bu dosya turu gosterilemez".into());
    }
    let meta = fs::metadata(&p).map_err(|_| "dosya bulunamadi".to_string())?;
    if meta.len() > 512 * 1024 {
        return Err("dosya cok buyuk (512 KB sinir)".into());
    }
    let raw = fs::read(&p).map_err(|e| format!("okunamadi: {e}"))?;
    Ok(String::from_utf8_lossy(&raw).to_string())
}

#[tauri::command]
pub fn server_save_file(
    app: tauri::AppHandle,
    id: String,
    path: String,
    content: String,
) -> Result<(), String> {
    let p = server_path(&app, &id, &path)?;
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_default();
    if !EDITABLE_EXT.contains(&ext.as_str()) {
        return Err("bu dosya turu yazilamaz".into());
    }
    if content.len() > 512 * 1024 {
        return Err("dosya cok buyuk (512 KB sinir)".into());
    }
    // server.properties yedegi
    if p.file_name().is_some_and(|n| n == "server.properties") {
        if let Ok(old) = fs::read(&p) {
            let _ = fs::write(p.with_extension("properties.bak"), old);
        }
    }
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
    }
    let tmp = p.with_extension("tmp");
    fs::write(&tmp, content).map_err(|e| format!("dosya yazilamadi: {e}"))?;
    fs::rename(&tmp, &p).map_err(|e| format!("dosya tasinamadi: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn server_mkdir(app: tauri::AppHandle, id: String, name: String) -> Result<(), String> {
    let n = name.trim().to_string();
    if n.is_empty() || n.len() > 64 || n.contains('/') || n.contains('\\') || n.contains("..") {
        return Err("gecersiz klasor adi".into());
    }
    let p = server_path(&app, &id, &n)?;
    if p.exists() {
        return Err("bu isimde dosya zaten var".into());
    }
    fs::create_dir_all(&p).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn server_delete_path(
    app: tauri::AppHandle,
    id: String,
    path: String,
) -> Result<(), String> {
    let p = server_path(&app, &id, &path)?;
    // Kok ve kritik dosyalar korunur
    let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if fname.is_empty()
        || matches!(
            fname,
            "server.jar" | "eula.txt" | "servers.json" | "server.log" | "last.pid"
        )
    {
        return Err("bu dosya silinemez".into());
    }
    if !p.exists() {
        return Err("dosya bulunamadi".into());
    }
    if p.is_dir() {
        fs::remove_dir_all(&p).map_err(|e| format!("silinemedi: {e}"))?;
    } else {
        fs::remove_file(&p).map_err(|e| format!("silinemedi: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers_json_defaults() {
        // Plan vektorunun harfi harfine hali (created_at YOK)
        let s: GameServer = serde_json::from_str(
            r#"{"id":"a","name":"b","version":"1.21"}"#,
        )
        .unwrap();
        assert_eq!(s.ram_mb, 2048);
        assert_eq!(s.cpu, 2);
        assert_eq!(s.max_players, 20);
        assert!(s.online_mode);
    }

    #[test]
    fn props_content() {
        let s = GameServer {
            id: "a".into(),
            name: "b".into(),
            version: "1.21".into(),
            kind: "paper".into(),
            launch_args: Vec::new(),
            created_at: 0,
            ram_mb: 2048,
            cpu: 2,
            motd: "Selam".into(),
            max_players: 30,
            online_mode: false,
            difficulty: "normal".into(),
            gamemode: "survival".into(),
            pvp: true,
            view_distance: 10,
        };
        let dir = std::env::temp_dir().join("fanet-test-props");
        let _ = std::fs::create_dir_all(&dir);
        write_server_properties(&dir, &s).unwrap();
        let text = std::fs::read_to_string(dir.join("server.properties")).unwrap();
        assert!(text.contains("motd=Selam"));
        assert!(text.contains("max-players=30"));
        assert!(text.contains("online-mode=false"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn props_sanitize() {
        assert_eq!(clean_motd("a\nserver-port=1234\r\nb"), "a");
        assert_eq!(clean_motd("  Selam  "), "Selam");
        assert_eq!(
            sanitize_choice("HARD", &["peaceful", "easy", "normal", "hard"], "normal"),
            "hard"
        );
        assert_eq!(
            sanitize_choice("x", &["peaceful", "easy", "normal", "hard"], "normal"),
            "normal"
        );
    }

    #[test]
    fn ram_args() {
        assert_eq!(jvm_ram_args(4096), ("-Xms2048M".into(), "-Xmx4096M".into()));
        assert_eq!(jvm_ram_args(512), ("-Xms512M".into(), "-Xmx512M".into()));
    }

    fn test_png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(w, h, image::Rgba([128, 0, 0, 255]));
        let mut buf = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .unwrap();
        buf
    }

    #[test]
    fn icon_resize() {
        let big = test_png(128, 64);
        let out = normalize_icon(&big).unwrap();
        let dec = image::load_from_memory(&out).unwrap();
        assert_eq!((dec.width(), dec.height()), (64, 64));
        assert!(normalize_icon(b"degil-png").is_err());
    }

    #[test]
    fn promote_keeps_old_on_bad_hash() {
        let dir = std::env::temp_dir().join("fanet-test-promote");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("server.jar"), b"eski-saglam").unwrap();
        std::fs::write(dir.join("server.jar.part"), b"yeni-bozuk").unwrap();
        assert!(promote_jar(&dir, Some("0000")).is_err());
        assert_eq!(
            std::fs::read(dir.join("server.jar")).unwrap(),
            b"eski-saglam"
        );
        std::fs::write(dir.join("server.jar.part"), b"yeni-iyi").unwrap();
        assert!(promote_jar(&dir, None).is_ok());
        assert_eq!(
            std::fs::read(dir.join("server.jar")).unwrap(),
            b"yeni-iyi"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
