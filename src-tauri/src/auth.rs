use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use tauri_plugin_opener::OpenerExt;

// ---------- Microsoft OAuth (gercek akis) ----------
// MS authorize -> localhost callback -> token -> XboxLive -> XSTS -> Minecraft -> profil.
// Refresh token OS keyring'de (Windows Credential Manager), MC oturumu dosyada.

/// Paylasimli Client ID: Ayarlar'da override edilebilir.
/// Fanet Azure uygulamasi Mojang allowlist onaylidir (aka.ms/mce-reviewappid).
/// Onay sonrasi birincil akis ms_login'dir; legacy-live sadece yedek olarak tutulur.
pub const DEFAULT_CLIENT_ID: &str = "5263413e-000a-4ebb-8b73-ff07ab610e6d";
const AUTHORIZE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const SCOPE: &str = "XboxLive.signin offline_access";
const KEYRING_SERVICE: &str = "fanet-launcher";
const KEYRING_ACCOUNT: &str = "ms-refresh-token";
const TOKEN_MARGIN_SECS: i64 = 300;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthStatus {
    pub signed_in: bool,
    pub name: Option<String>,
    pub uuid: Option<String>,
    pub account_type: String, // "offline" | "microsoft"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchSession {
    pub uuid: String,
    pub token: String,
    pub user_type: String, // "msa" | "mojang"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct MsSession {
    pub(crate) mc_name: String,
    pub(crate) mc_uuid: String, // tireli
    pub(crate) mc_token: String,
    pub(crate) expires_at: i64, // epoch sn
    #[serde(default)]
    pub(crate) legacy: bool,
}

fn now_secs() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

use crate::minecraft::fanet_root;

fn session_file(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(fanet_root(app)?.join("ms_session.json"))
}

fn load_session(app: &tauri::AppHandle) -> Option<MsSession> {
    let file = session_file(app).ok()?;
    let raw = fs::read_to_string(file).ok()?;
    let mut s: MsSession = serde_json::from_str(&raw).ok()?;
    if !s.mc_token.is_empty() || !s.mc_name.is_empty() {
        // Eski duz-metin formati: keyring'e tasi (dosya temiz yazilir)
        let _ = save_session(app, &s);
    }
    s.mc_token = read_mc_token()?;
    if s.mc_token.is_empty() {
        return None;
    }
    // Kimlik yoksa (bozuk keyring) oturum gecersiz
    let (name, uuid) = read_mc_identity()?;
    s.mc_name = name;
    s.mc_uuid = uuid;
    Some(s)
}

fn save_session(app: &tauri::AppHandle, s: &MsSession) -> Result<(), String> {
    // Oturum sirri keyring'de (DPAPI); dosyaya duz metin dusmez
    if !s.mc_token.is_empty() {
        store_mc_token(&s.mc_token)?;
    }
    if !s.mc_name.is_empty() {
        store_mc_identity(&s.mc_name, &s.mc_uuid)?;
    }
    let mut disk = s.clone();
    disk.mc_token.clear();
    disk.mc_name.clear();
    disk.mc_uuid.clear();
    let raw = serde_json::to_string_pretty(&disk).map_err(|e| format!("json yazilamadi: {e}"))?;
    let file = session_file(app)?;
    let tmp = file.with_extension("json.tmp");
    fs::write(&tmp, raw).map_err(|e| format!("dosya yazilamadi: {e}"))?;
    fs::rename(&tmp, &file).map_err(|e| format!("dosya tasinamadi: {e}"))?;
    Ok(())
}

fn delete_session(app: &tauri::AppHandle) {
    if let Ok(f) = session_file(app) {
        let _ = fs::remove_file(f);
    }
    clear_mc_token();
}

fn kr_write(account: &str, value: &str) -> Result<(), String> {
    // set_secret ham UTF-8 bayt yazar: Windows CredWriteW 2560 byte sinirinda UTF-16'nin 2 kati kapasite.
    keyring::Entry::new(KEYRING_SERVICE, account)
        .map_err(|e| format!("keyring acilamadi: {e}"))?
        .set_secret(value.as_bytes())
        .map_err(|e| format!("oturum bilgisi saklanamadi ({account}): {e}"))
}

fn kr_read(account: &str) -> Option<String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, account).ok()?;
    if let Ok(bytes) = entry.get_secret() {
        if let Ok(s) = String::from_utf8(bytes) {
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    entry.get_password().ok().filter(|s| !s.is_empty())
}

fn kr_delete(account: &str) {
    if let Ok(e) = keyring::Entry::new(KEYRING_SERVICE, account) {
        let _ = e.delete_credential();
    }
}

fn store_refresh(refresh: &str) -> Result<(), String> {
    kr_write(KEYRING_ACCOUNT, refresh)
}

fn read_refresh() -> Option<String> {
    kr_read(KEYRING_ACCOUNT)
}

fn clear_refresh() {
    kr_delete(KEYRING_ACCOUNT);
}

const KEYRING_MC_TOKEN: &str = "mc-access-token";
const KEYRING_MC_NAME: &str = "mc-name";
const KEYRING_MC_UUID: &str = "mc-uuid";

fn store_mc_token(token: &str) -> Result<(), String> {
    kr_write(KEYRING_MC_TOKEN, token)
}

fn read_mc_token() -> Option<String> {
    kr_read(KEYRING_MC_TOKEN)
}

/// Oturum kimligi (ad + uuid) keyring'de tutulur; dosyada yalnizca son kullanma kalir.
fn store_mc_identity(name: &str, uuid: &str) -> Result<(), String> {
    kr_write(KEYRING_MC_NAME, name)?;
    kr_write(KEYRING_MC_UUID, uuid)
}

fn read_mc_identity() -> Option<(String, String)> {
    let name = kr_read(KEYRING_MC_NAME)?;
    let uuid = kr_read(KEYRING_MC_UUID)?;
    if name.is_empty() || uuid.is_empty() {
        return None;
    }
    Some((name, uuid))
}

fn clear_mc_token() {
    for account in [KEYRING_MC_TOKEN, KEYRING_MC_NAME, KEYRING_MC_UUID] {
        kr_delete(account);
    }
}

/// Client ID cozumu: parametre > Ayarlar > gomulu varsayilan.
pub fn resolve_client_id(app: &tauri::AppHandle, param: Option<String>) -> String {
    if let Some(id) = param {
        if !id.trim().is_empty() {
            return id.trim().to_string();
        }
    }
    let stored = crate::settings::get_client_id(app);
    if !stored.trim().is_empty() {
        return stored;
    }
    DEFAULT_CLIENT_ID.to_string()
}

fn http() -> &'static reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_default()
    })
}

// ---------- PKCE ----------
fn pkce_pair() -> (String, String) {
    use base64::Engine as _;
    use rand::RngCore;
    let mut buf = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    let verifier = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(buf);
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(verifier.as_bytes());
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(hash);
    (verifier, challenge)
}

fn new_state() -> String {
    uuid::Uuid::new_v4().to_string().replace('-', "")
}

// ---------- localhost callback ----------
async fn wait_for_code(
    listener: tokio::net::TcpListener,
    want_state: &str,
) -> Result<String, String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (mut socket, _) = tokio::time::timeout(Duration::from_secs(300), listener.accept())
        .await
        .map_err(|_| "tarayicidan donus gelmedi (5 dk zaman asimi)".to_string())?
        .map_err(|e| format!("baglanti hatasi: {e}"))?;

    let mut buf = vec![0u8; 16384];
    // Istek parcali gelebilir: header sonu gelene dek oku
    let mut n = 0usize;
    loop {
        let m = socket
            .read(&mut buf[n..])
            .await
            .map_err(|e| format!("okunamadi: {e}"))?;
        if m == 0 {
            break;
        }
        n += m;
        if n == buf.len() || String::from_utf8_lossy(&buf[..n]).contains("\r\n\r\n") {
            break;
        }
    }
    let req = String::from_utf8_lossy(&buf[..n]).to_string();
    let line = req.lines().next().unwrap_or("");
    // "GET /?code=...&state=... HTTP/1.1"
    let path = line
        .split_whitespace()
        .nth(1)
        .ok_or("gecersiz callback istegi")?;

    let mut code: Option<String> = None;
    let mut state: Option<String> = None;
    let mut err: Option<String> = None;
    let mut err_desc: Option<String> = None;
    let query = path.split('?').nth(1).unwrap_or("");
    for kv in query.split('&') {
        let mut it = kv.splitn(2, '=');
        let (k, v) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
        let v = url_decode(v);
        match k {
            "code" => code = Some(v),
            "state" => state = Some(v),
            "error" => err = Some(v),
            "error_description" => err_desc = Some(v),
            _ => {}
        }
    }

    let (ok, title, msg): (bool, String, String) = if let Some(e) = err {
        (
            false,
            "Giris iptal edildi".to_string(),
            err_desc.unwrap_or(e),
        )
    } else if state.as_deref() != Some(want_state) {
        (false, "Guvenlik hatasi".to_string(), "state eslesmedi".to_string())
    } else if let Some(c) = code.clone() {
        if c.is_empty() {
            (false, "Hata".to_string(), "bos code".to_string())
        } else {
            (true, "Giris tamam".to_string(), "Fanet Launcher'a donebilirsiniz.".to_string())
        }
    } else {
        (false, "Hata".to_string(), "code alinamadi".to_string())
    };

    let body = format!(
        "<html><body style='background:#0a0a0a;color:#eee;font-family:sans-serif;text-align:center;padding-top:60px'><h2>{}</h2><p>{}</p></body></html>",
        html_esc(&title),
        html_esc(&msg)
    );
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = socket.write_all(resp.as_bytes()).await;

    if ok {
        Ok(code.unwrap())
    } else {
        Err(msg)
    }
}

fn url_decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.as_bytes().iter();
    while let Some(&b) = it.next() {
        match b {
            b'+' => out.push(' '),
            b'%' => {
                let h = it.next().copied().unwrap_or(b'0');
                let l = it.next().copied().unwrap_or(b'0');
                let hex = |c: u8| (c as char).to_digit(16).unwrap_or(0) as u8;
                out.push((hex(h) << 4 | hex(l)) as char);
            }
            _ => out.push(b as char),
        }
    }
    // UTF-8 bozulmussa duzeltmeyi dene
    out
}

fn html_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

// ---------- MS token degisimi ----------
#[derive(Debug, Deserialize)]
struct TokenResp {
    access_token: Option<String>,
    refresh_token: Option<String>,
    #[allow(dead_code)]
    expires_in: Option<i64>,
    error: Option<String>,
    error_description: Option<String>,
}

async fn exchange_code(
    code: &str,
    verifier: &str,
    redirect_uri: &str,
    client_id: &str,
) -> Result<(String, String), String> {
    let params = [
        ("client_id", client_id),
        ("scope", SCOPE),
        ("code", code),
        ("redirect_uri", redirect_uri),
        ("grant_type", "authorization_code"),
        ("code_verifier", verifier),
    ];
    let r: TokenResp = http()
        .post(TOKEN_URL)
        .form(&params)
        .send()
        .await
        .map_err(|e| format!("token istegi basarisiz: {e}"))?
        .error_for_status()
        .map_err(|e| format!("token HTTP hata: {e}"))?
        .json()
        .await
        .map_err(|e| format!("token cevabi cozulemedi: {e}"))?;
    if let Some(e) = r.error {
        return Err(r.error_description.unwrap_or(e));
    }
    match (r.access_token, r.refresh_token) {
        (Some(a), Some(rf)) => Ok((a, rf)),
        _ => Err("token cevabi eksik".into()),
    }
}

async fn refresh_ms_token(refresh: &str, client_id: &str) -> Result<(String, String), String> {
    let params = [
        ("client_id", client_id),
        ("scope", SCOPE),
        ("refresh_token", refresh),
        ("grant_type", "refresh_token"),
    ];
    let r: TokenResp = http()
        .post(TOKEN_URL)
        .form(&params)
        .send()
        .await
        .map_err(|e| format!("yenileme istegi basarisiz: {e}"))?
        .error_for_status()
        .map_err(|e| format!("yenileme HTTP hata (tekrar giris gerekebilir): {e}"))?
        .json()
        .await
        .map_err(|e| format!("yenileme cevabi cozulemedi: {e}"))?;
    if let Some(e) = r.error {
        return Err(r.error_description.unwrap_or(e));
    }
    match r.access_token {
        Some(a) => Ok((a, r.refresh_token.unwrap_or_else(|| refresh.to_string()))),
        None => Err("yenileme cevabi eksik".into()),
    }
}

async fn refresh_legacy_token(refresh: &str) -> Result<(String, String), String> {
    let params = [
        ("client_id", LEGACY_CLIENT_ID),
        ("refresh_token", refresh),
        ("grant_type", "refresh_token"),
        ("redirect_uri", LEGACY_REDIRECT),
        ("scope", LEGACY_SCOPE),
    ];
    let r: LegacyTokenResp = http()
        .post("https://login.live.com/oauth20_token.srf")
        .form(&params)
        .send()
        .await
        .map_err(|e| format!("live yenileme istegi basarisiz: {e}"))?
        .error_for_status()
        .map_err(|e| format!("live yenileme HTTP hata: {e}"))?
        .json()
        .await
        .map_err(|e| format!("live yenileme cevabi cozulemedi: {e}"))?;
    if let Some(e) = r.error {
        return Err(r.error_description.unwrap_or(e));
    }
    match r.access_token {
        Some(a) => Ok((a, r.refresh_token.unwrap_or_else(|| refresh.to_string()))),
        None => Err("live yenileme cevabi eksik".into()),
    }
}

// ---------- Xbox zinciri ----------
#[derive(Debug, Deserialize)]
struct XblResp {
    #[serde(rename = "Token")]
    token: Option<String>,
    #[serde(rename = "DisplayClaims")]
    claims: Option<XblClaims>,
    #[serde(rename = "XErr")]
    xerr: Option<i64>,
    #[serde(rename = "Message")]
    #[allow(dead_code)]
    message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct XblClaims {
    xui: Option<Vec<Xui>>,
}

#[derive(Debug, Deserialize)]
struct Xui {
    uhs: Option<String>,
}

fn xbl_err_msg(xerr: i64) -> String {
    match xerr {
        2148916233 => "bu Microsoft hesabinda Xbox profili yok (once xbox.com'da ucretsiz profil olusturun)".into(),
        2148916235 => "bu hesap cocuk hesabi / Aile grubu onayi gerekli (account.xbox.com)".into(),
        2148916238 => "bu bolgede Xbox Live kullanilamiyor".into(),
        _ => format!("Xbox hatasi (XErr {xerr})"),
    }
}

async fn xbox_live(ms_token: &str) -> Result<(String, String), String> {
    let body = serde_json::json!({
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("d={ms_token}")
        },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT"
    });
    let r: XblResp = http()
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("XboxLive istegi basarisiz: {e}"))?
        .json()
        .await
        .map_err(|e| format!("XboxLive cevabi cozulemedi: {e}"))?;
    if let Some(x) = r.xerr {
        return Err(xbl_err_msg(x));
    }
    let token = r.token.ok_or("XboxLive token yok")?;
    let uhs = r
        .claims
        .and_then(|c| c.xui)
        .and_then(|mut v| v.pop())
        .and_then(|x| x.uhs)
        .ok_or("Xbox uhs bulunamadi")?;
    Ok((token, uhs))
}

async fn xsts(xbl_token: &str) -> Result<(String, String), String> {
    let body = serde_json::json!({
        "Properties": {
            "SandboxId": "RETAIL",
            "UserTokens": [xbl_token]
        },
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT"
    });
    let r: XblResp = http()
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("XSTS istegi basarisiz: {e}"))?
        .json()
        .await
        .map_err(|e| format!("XSTS cevabi cozulemedi: {e}"))?;
    if let Some(x) = r.xerr {
        return Err(xbl_err_msg(x));
    }
    let token = r.token.ok_or("XSTS token yok")?;
    let uhs = r
        .claims
        .and_then(|c| c.xui)
        .and_then(|mut v| v.pop())
        .and_then(|x| x.uhs)
        .ok_or("XSTS uhs bulunamadi")?;
    Ok((token, uhs))
}

#[derive(Debug, Deserialize)]
struct McLoginResp {
    access_token: Option<String>,
    expires_in: Option<i64>,
}

async fn mc_login(uhs: &str, xsts_token: &str) -> Result<(String, i64), String> {
    let body = serde_json::json!({
        "identityToken": format!("XBL3.0 x={uhs};{xsts_token}")
    });
    let resp = http()
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Minecraft girisi basarisiz: {e}"))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let raw = resp.text().await.unwrap_or_default();
        let snippet: String = raw.chars().take(300).collect();
        if status == reqwest::StatusCode::FORBIDDEN {
            return Err(format!(
                "Minecraft girisi reddedildi (403 - Invalid app registration). Kullandiginiz Azure uygulamasi Mojang allowlist'inde degil olabilir; Ayarlar > Hesap'taki Client ID'yi kontrol edin (bos = gomulu Fanet uygulamasi) veya yedek giris yontemini deneyin. Detay: {snippet}"
            ));
        }
        return Err(format!("Minecraft giris HTTP hata: {status}. Detay: {snippet}"));
    }
    let r: McLoginResp = resp
        .json()
        .await
        .map_err(|e| format!("Minecraft giris cevabi cozulemedi: {e}"))?;
    match (r.access_token, r.expires_in) {
        (Some(t), Some(e)) => Ok((t, e)),
        (Some(t), None) => Ok((t, 86400)),
        _ => Err("Minecraft token yok".into()),
    }
}

#[derive(Debug, Deserialize)]
struct McProfile {
    id: Option<String>, // tiresiz 32 hex
    name: Option<String>,
}

fn dash_uuid(raw: &str) -> String {
    let h: String = raw.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if h.len() != 32 {
        return raw.to_string();
    }
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

async fn mc_profile(mc_token: &str) -> Result<(String, String), String> {
    let resp = http()
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(mc_token)
        .send()
        .await
        .map_err(|e| format!("profil istegi basarisiz: {e}"))?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("bu hesapta Minecraft Java lisansi yok (veya profil henuz olusmamis)".into());
    }
    let p: McProfile = resp
        .error_for_status()
        .map_err(|e| format!("profil HTTP hata: {e}"))?
        .json()
        .await
        .map_err(|e| format!("profil cevabi cozulemedi: {e}"))?;
    match (p.id, p.name) {
        (Some(id), Some(name)) => Ok((dash_uuid(&id), name)),
        _ => Err("profil eksik (lisans yok?)".into()),
    }
}

#[derive(Debug, Deserialize)]
struct McCape {
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    url: Option<String>,
}

/// Aktif pelerinin doku URL'si (yoksa None). Secme API'de yok, yalnizca goruntuleme.
#[tauri::command]
pub async fn active_cape(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let Some(s) = ensure_fresh_session(&app).await else {
        return Ok(None);
    };
    let capes: Vec<McCape> = http()
        .get("https://api.minecraftservices.com/minecraft/profile/capes")
        .bearer_auth(&s.mc_token)
        .send()
        .await
        .map_err(|e| format!("pelerin istegi basarisiz: {e}"))?
        .error_for_status()
        .map_err(|e| format!("pelerin HTTP hata: {e}"))?
        .json()
        .await
        .map_err(|e| format!("pelerin cevabi cozulemedi: {e}"))?;
    Ok(capes
        .into_iter()
        .find(|c| c.state.as_deref() == Some("ACTIVE"))
        .and_then(|c| c.url)
        .filter(|u| !u.is_empty()))
}

/// MS access token'dan tam MC oturumu kurar (Xbox+XSTS+MC+profil) ve saklar.
async fn establish_session(
    app: &tauri::AppHandle,
    ms_access: &str,
    ms_refresh: &str,
    legacy: bool,
) -> Result<MsSession, String> {
    let (xbl, uhs1) = xbox_live(ms_access).await?;
    let (xsts_tok, uhs) = xsts(&xbl).await?;
    let _ = uhs1;
    let (mc_token, expires_in) = mc_login(&uhs, &xsts_tok).await?;
    let (uuid, name) = mc_profile(&mc_token).await?;
    let sess = MsSession {
        mc_name: name,
        mc_uuid: uuid,
        mc_token,
        expires_at: now_secs() + expires_in - 60,
        legacy,
    };
    store_refresh(ms_refresh)?;
    save_session(app, &sess)?;
    Ok(sess)
}

async fn refresh_with_fallback(
    app: &tauri::AppHandle,
    refresh: &str,
    prefer_legacy: bool,
) -> Result<MsSession, String> {
    let client_id = resolve_client_id(app, None);
    let first = if prefer_legacy {
        refresh_legacy_token(refresh).await.map(|t| (t, true))
    } else {
        refresh_ms_token(refresh, &client_id).await.map(|t| (t, false))
    };
    let ((ms_access, ms_refresh), used_legacy) = match first {
        Ok(v) => v,
        Err(first_err) => {
            let second = if prefer_legacy {
                refresh_ms_token(refresh, &client_id).await.map(|t| (t, false))
            } else {
                refresh_legacy_token(refresh).await.map(|t| (t, true))
            };
            match second {
                Ok(v) => v,
                Err(_) => return Err(first_err),
            }
        }
    };
    establish_session(app, &ms_access, &ms_refresh, used_legacy).await
}

pub(crate) async fn force_refresh_session(app: &tauri::AppHandle) -> Result<MsSession, String> {
    let prefer_legacy = load_session(app).map(|s| s.legacy).unwrap_or(false);
    let refresh = read_refresh().ok_or("oturum suresi doldu — tekrar Microsoft girisi yapin")?;
    refresh_with_fallback(app, &refresh, prefer_legacy).await
}

pub(crate) async fn ensure_fresh_session_res(app: &tauri::AppHandle) -> Result<MsSession, String> {
    if let Some(s) = load_session(app) {
        if s.expires_at - TOKEN_MARGIN_SECS > now_secs() {
            return Ok(s);
        }
        // Suresi dolmus veya dolmak uzere: yenilemeyi dene
        if let Some(refresh) = read_refresh() {
            match refresh_with_fallback(app, &refresh, s.legacy).await {
                Ok(fresh) => return Ok(fresh),
                Err(e) => {
                    // Henuz kesin dolmadiysa mevcut token'i kullanmaya devam et
                    if s.expires_at > now_secs() {
                        return Ok(s);
                    }
                    return Err(format!(
                        "Microsoft oturumu yenilenemedi ({e}) — tekrar giris yapin"
                    ));
                }
            }
        }
        if s.expires_at > now_secs() {
            return Ok(s);
        }
        return Err("Microsoft oturumu suresi doldu — tekrar giris yapin".into());
    }
    // Oturum dosyasi/token eksikse bile keyring'deki refresh token ile kurtar
    if let Some(refresh) = read_refresh() {
        return refresh_with_fallback(app, &refresh, false)
            .await
            .map_err(|e| format!("Microsoft oturumu yenilenemedi ({e}) — tekrar giris yapin"));
    }
    Err("once Microsoft girisi yapin".into())
}

pub(crate) async fn ensure_fresh_session(app: &tauri::AppHandle) -> Option<MsSession> {
    ensure_fresh_session_res(app).await.ok()
}

// ---------- Komutlar ----------
#[tauri::command]
pub async fn auth_status(app: tauri::AppHandle) -> AuthStatus {
    match ensure_fresh_session(&app).await {
        Some(s) => AuthStatus {
            signed_in: true,
            name: Some(s.mc_name),
            uuid: Some(s.mc_uuid),
            account_type: "microsoft".into(),
        },
        None => AuthStatus {
            signed_in: false,
            name: None,
            uuid: None,
            account_type: "offline".into(),
        },
    }
}

/// Tam giris akisi: tarayici acar, localhost'ta kodu bekler, zinciri kurar.
#[tauri::command]
pub async fn ms_login(
    app: tauri::AppHandle,
    client_id: Option<String>,
) -> Result<AuthStatus, String> {
    let client_id = resolve_client_id(&app, client_id);
    if client_id.trim().is_empty() {
        return Err("Client ID bos. Ayarlar > Hesap'a Client ID girin.".into());
    }

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|e| format!("localhost dinlenemedi: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("port alinamadi: {e}"))?
        .port();
    let redirect_uri = format!("http://localhost:{port}");
    let (verifier, challenge) = pkce_pair();
    let state = new_state();

    let url = format!(
        "{AUTHORIZE_URL}?client_id={cid}&response_type=code&redirect_uri={redir}&scope={scope}&code_challenge={ch}&code_challenge_method=S256&state={state}&prompt=select_account",
        cid = urlenc(&client_id),
        redir = urlenc(&redirect_uri),
        scope = urlenc(SCOPE),
        ch = urlenc(&challenge),
        state = urlenc(&state),
    );

    app.opener()
        .open_url(&url, None::<&str>)
        .map_err(|e| format!("tarayici acilamadi: {e}"))?;

    let code = wait_for_code(listener, &state).await?;
    let (ms_access, ms_refresh) = exchange_code(&code, &verifier, &redirect_uri, &client_id).await?;
    let sess = establish_session(&app, &ms_access, &ms_refresh, false).await?;
    Ok(AuthStatus {
        signed_in: true,
        name: Some(sess.mc_name),
        uuid: Some(sess.mc_uuid),
        account_type: "microsoft".into(),
    })
}

fn urlenc(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// Baslatma icin oturum cozumu: isim MS oturumuyla eslesirse gercek token, yoksa offline.
#[tauri::command]
pub async fn launch_session(app: tauri::AppHandle, username: String) -> Result<LaunchSession, String> {
    let name = username.trim();
    if let Some(s) = ensure_fresh_session(&app).await {
        if !name.is_empty() && s.mc_name.eq_ignore_ascii_case(name) {
            return Ok(LaunchSession {
                uuid: s.mc_uuid,
                token: s.mc_token,
                user_type: "msa".into(),
            });
        }
    }
    if name.is_empty() {
        return Err("once giris yapin (oyuncu adi bos)".into());
    }
    // Offline fallback (Authlib uyumlu UUID)
    let uuid = crate::launcher::offline_uuid(name);
    Ok(LaunchSession {
        uuid,
        token: "0".into(),
        user_type: "mojang".into(),
    })
}

#[tauri::command]
pub fn ms_logout(app: tauri::AppHandle) -> Result<(), String> {
    delete_session(&app);
    clear_refresh();
    Ok(())
}

// Geriye uyumluluk: eski stub imzalar (frontend artik ms_login kullaniyor)
#[tauri::command]
pub async fn ms_login_start(client_id: Option<String>) -> Result<String, String> {
    let id = client_id.unwrap_or_default();
    if id.trim().is_empty() {
        return Err("Client ID bos. Ayarlar > Hesap'a Client ID girin.".into());
    }
    Ok(format!("{AUTHORIZE_URL}?client_id={id}"))
}

#[tauri::command]
pub async fn ms_login_complete(_code: String) -> Result<AuthStatus, String> {
    Err("dogrudan ms_login komutunu kullanin".into())
}

// ---------- Legacy-live provider (onay sonrasi yedek yontem) ----------
// Resmi Minecraft Launcher'in herkese acik istemcisini kullanir; giris ekrani
// Microsoft'un resmi "Minecraft Launcher" onayi olarak gorunur.
// Birincil akis ms_login'dir; bu yalnizca sorun giderme/yedek icin tutulur.
// Akis: tarayicida giris -> oauth20_desktop.srf adresindeki kodu yapistir.

const LEGACY_CLIENT_ID: &str = "00000000402b5328";
const LEGACY_REDIRECT: &str = "https://login.live.com/oauth20_desktop.srf";
const LEGACY_SCOPE: &str = "service::user.auth.xboxlive.com::MBI_SSL";

/// Tarayicida acilacak legacy giris URL'i.
#[tauri::command]
pub async fn legacy_login_url(app: tauri::AppHandle) -> Result<String, String> {
    let url = format!(
        "https://login.live.com/oauth20_authorize.srf?client_id={LEGACY_CLIENT_ID}&response_type=code&redirect_uri={redir}&scope={scope}&display=touch&locale=tr",
        redir = urlenc(LEGACY_REDIRECT),
        scope = urlenc(LEGACY_SCOPE),
    );
    app.opener()
        .open_url(&url, None::<&str>)
        .map_err(|e| format!("tarayici acilamadi: {e}"))?;
    Ok(url)
}

#[derive(Debug, Deserialize)]
struct LegacyTokenResp {
    access_token: Option<String>,
    refresh_token: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

/// Yapistirilan kod veya tam callback URL'inden kodu cikarir.
fn extract_legacy_code(input: &str) -> Result<String, String> {
    let t = input.trim();
    if t.is_empty() {
        return Err("kod bos".into());
    }
    if !t.contains("code=") {
        return Ok(t.to_string());
    }
    let query = t.split('?').nth(1).unwrap_or(t);
    for kv in query.split('&') {
        let mut it = kv.splitn(2, '=');
        if it.next().unwrap_or("") == "code" {
            let c = it.next().unwrap_or("");
            if !c.is_empty() {
                return Ok(url_decode(c));
            }
        }
    }
    Err("adreste code bulunamadi".into())
}

/// Legacy kodla giris: live.com token takasi + ayni Xbox zinciri.
#[tauri::command]
pub async fn legacy_login(app: tauri::AppHandle, code_input: String) -> Result<AuthStatus, String> {
    let code = extract_legacy_code(&code_input)?;
    let params = [
        ("client_id", LEGACY_CLIENT_ID),
        ("code", code.as_str()),
        ("grant_type", "authorization_code"),
        ("redirect_uri", LEGACY_REDIRECT),
        ("scope", LEGACY_SCOPE),
    ];
    let r: LegacyTokenResp = http()
        .post("https://login.live.com/oauth20_token.srf")
        .form(&params)
        .send()
        .await
        .map_err(|e| format!("live token istegi basarisiz: {e}"))?
        .error_for_status()
        .map_err(|e| format!("live token HTTP hata (kod tek kullanimliktir, yeniden alin): {e}"))?
        .json()
        .await
        .map_err(|e| format!("live token cevabi cozulemedi: {e}"))?;
    if let Some(e) = r.error {
        return Err(r.error_description.unwrap_or(e));
    }
    let (ms_access, ms_refresh) = match (r.access_token, r.refresh_token) {
        (Some(a), Some(rf)) => (a, rf),
        _ => return Err("live token cevabi eksik".into()),
    };
    let sess = establish_session(&app, &ms_access, &ms_refresh, true).await?;
    Ok(AuthStatus {
        signed_in: true,
        name: Some(sess.mc_name),
        uuid: Some(sess.mc_uuid),
        account_type: "microsoft".into(),
    })
}

/// Skin yukleme (yalnizca MS hesabi): PNG sec -> minecraftservices'e multipart yukle.
/// Iptalde Err("iptal") doner; frontend sessiz gecer (import_mrpack ile ayni sozlesme).
#[tauri::command]
pub async fn upload_skin(app: tauri::AppHandle, variant: String) -> Result<(), String> {
    let variant = variant.trim().to_lowercase();
    if variant != "classic" && variant != "slim" {
        return Err("gecersiz model (classic/slim)".into());
    }
    let sess = ensure_fresh_session_res(&app).await?;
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
    check_png(&bytes)?;
    push_skin_with_retry(&app, &sess.mc_token, bytes, &variant).await
}

pub(crate) async fn push_skin_with_retry(
    app: &tauri::AppHandle,
    mc_token: &str,
    bytes: Vec<u8>,
    variant: &str,
) -> Result<(), String> {
    match push_skin_bytes(mc_token, bytes.clone(), variant).await {
        Ok(()) => Ok(()),
        Err(e) if e.contains("(401") => {
            let fresh = force_refresh_session(app).await?;
            push_skin_bytes(&fresh.mc_token, bytes, variant).await
        }
        Err(e) => Err(e),
    }
}

/// PNG imza + boyut kontrolu (skin dosyalari icin).
pub(crate) fn check_png(bytes: &[u8]) -> Result<(), String> {
    if !bytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]) {
        return Err("secilen dosya PNG degil".into());
    }
    if bytes.len() > 512 * 1024 {
        return Err("dosya cok buyuk (512 KB sinir)".into());
    }
    Ok(())
}

/// PNG bytes'i MS profiline yukler (multipart).
pub(crate) async fn push_skin_bytes(
    mc_token: &str,
    bytes: Vec<u8>,
    variant: &str,
) -> Result<(), String> {
    let file = reqwest::multipart::Part::bytes(bytes)
        .file_name("skin.png")
        .mime_str("image/png")
        .map_err(|e| format!("parca hazirlanamadi: {e}"))?;
    let form = reqwest::multipart::Form::new()
        .text("variant", variant.to_string())
        .part("file", file);
    let resp = http()
        .post("https://api.minecraftservices.com/minecraft/profile/skins")
        .bearer_auth(mc_token)
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("yukleme basarisiz: {e}"))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let raw = resp.text().await.unwrap_or_default();
        let snippet: String = raw.chars().take(200).collect();
        return Err(format!("skin reddedildi ({status}): {snippet}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn keyring_persists_large_jwt_secret() {
        // Gercek OS keyring dogrulamasi: iki ayri Entry ornegi arasinda 1600 byte JWT saklanip okunmali
        let svc = "fanet-launcher-test";
        let acct = format!("jwt-{}", uuid::Uuid::new_v4());
        let big_jwt = "e".repeat(1600);
        let w = keyring::Entry::new(svc, &acct).unwrap();
        w.set_secret(big_jwt.as_bytes()).unwrap();
        let r = keyring::Entry::new(svc, &acct).unwrap();
        let got = String::from_utf8(r.get_secret().unwrap()).unwrap();
        let _ = r.delete_credential();
        assert_eq!(got, big_jwt);
    }
}
