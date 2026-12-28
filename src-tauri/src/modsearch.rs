use serde::{Deserialize, Serialize};

use crate::instance::instance_dir;
use crate::minecraft::{dl_retry, http};

// ---------- Birlesik mod arama: Modrinth + CurseForge ----------
// Modrinth anahtar istemez. CurseForge resmi API'si x-api-key ister;
// Ayarlar > Hesap'ta girilmezse yalnizca Modrinth taranir.

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModSearchResult {
    pub platform: String, // "modrinth" | "curseforge"
    pub id: String,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub downloads: u64,
    pub icon_url: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub likes: Option<u64>,
    #[serde(default)]
    pub updated: Option<String>, // ISO tarih
    #[serde(default)]
    pub categories: Vec<String>,
    /// "client" | "server" | "both" | "" (bilinmiyor)
    #[serde(default)]
    pub side: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchPage {
    pub items: Vec<ModSearchResult>,
    pub total: u64,
}

/// Arama turu: mod | modpack | resourcepack | datapack | shader
fn norm_kind(kind: &str) -> &str {
    match kind {
        "modpack" | "resourcepack" | "datapack" | "shader" => kind,
        _ => "mod",
    }
}

/// Siralama: relevance | downloads | updated
fn norm_sort(sort: &str, q: &str) -> String {
    match sort {
        "downloads" | "updated" | "relevance" => sort.to_string(),
        _ => {
            if q.trim().is_empty() {
                "downloads".to_string()
            } else {
                "relevance".to_string()
            }
        }
    }
}

#[tauri::command]
pub async fn search_mods(
    app: tauri::AppHandle,
    query: String,
    kind: Option<String>,
    sort: Option<String>,
    page: Option<u64>,
    platform: Option<String>,
) -> Result<SearchPage, String> {
    // Bos sorgu = populer listesi (Keşfet sekmesi)
    let q = query.trim().to_string();
    let kind = norm_kind(kind.as_deref().unwrap_or("mod")).to_string();
    let sort = norm_sort(sort.as_deref().unwrap_or(""), &q).to_string();
    let page = page.unwrap_or(0);
    let plat = platform.as_deref().unwrap_or("all");
    let mut out = Vec::new();
    let mut total = 0u64;
    let mut errors = Vec::new();

    if plat == "all" || plat == "modrinth" {
        match modrinth_search(&q, &kind, &sort, page).await {
            Ok(pg) => {
                total += pg.total;
                out.extend(pg.items);
            }
            Err(e) => errors.push(format!("Modrinth: {e}")),
        }
    }
    let _ = &app;
    if plat == "all" || plat == "curseforge" {
        match curseforge_search(&q, &kind, &sort, page).await {
            Ok(pg) => {
                total += pg.total;
                out.extend(pg.items);
            }
            Err(e) => errors.push(format!("CurseForge: {e}")),
        }
    }
    if out.is_empty() && !errors.is_empty() {
        return Err(errors.join(" | "));
    }
    out.sort_by(|a, b| b.downloads.cmp(&a.downloads));
    Ok(SearchPage { items: out, total })
}

// ---------- Modrinth (anahtarsiz) ----------

#[derive(Deserialize)]
struct MrSearch {
    hits: Vec<MrHit>,
    #[serde(default)]
    total_hits: u64,
}
#[derive(Deserialize)]
struct MrHit {
    project_id: String,
    slug: String,
    title: String,
    description: String,
    downloads: u64,
    icon_url: Option<String>,
    #[serde(default)]
    author: Option<String>,
    #[serde(default)]
    follows: Option<u64>,
    #[serde(default)]
    date_modified: Option<String>,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    client_side: Option<String>,
    #[serde(default)]
    server_side: Option<String>,
}

/// Sayfa boyutu (arama sekmelerinde).
pub const PAGE_SIZE: u64 = 20;

fn mod_side(client: &Option<String>, server: &Option<String>) -> String {
    let ok = |s: &Option<String>| matches!(s.as_deref(), Some("required") | Some("optional"));
    match (ok(client), ok(server)) {
        (true, true) => "both".into(),
        (true, false) => "client".into(),
        (false, true) => "server".into(),
        _ => String::new(),
    }
}

async fn modrinth_search(
    q: &str,
    kind: &str,
    sort: &str,
    page: u64,
) -> Result<SearchPage, String> {
    let facets = format!(r#"[["project_type:{kind}"]]"#);
    let index = match sort {
        "downloads" => "downloads",
        "updated" => "updated",
        _ => "relevance",
    };
    let offset = (page * PAGE_SIZE).to_string();
    let r: MrSearch = http()
        .get("https://api.modrinth.com/v2/search")
        .query(&[
            ("query", q),
            ("limit", "20"),
            ("offset", offset.as_str()),
            ("index", index),
            ("facets", facets.as_str()),
        ])
        .send()
        .await
        .map_err(|e| format!("istek basarisiz: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP {e}"))?
        .json()
        .await
        .map_err(|e| format!("cevap cozulemedi: {e}"))?;
    Ok(SearchPage {
        total: r.total_hits,
        items: r
            .hits
            .into_iter()
            .map(|h| ModSearchResult {
                platform: "modrinth".into(),
                id: h.project_id,
                slug: h.slug,
                name: h.title,
                description: h.description,
                downloads: h.downloads,
                icon_url: h.icon_url,
                author: h.author.filter(|a| !a.is_empty()),
                likes: h.follows,
                updated: h.date_modified,
                categories: h.categories.into_iter().take(2).collect(),
                side: mod_side(&h.client_side, &h.server_side),
            })
            .collect(),
    })
}

#[derive(Deserialize)]
struct MrVersion {
    #[serde(default)]
    files: Vec<MrFile>,
}
#[derive(Deserialize)]
struct MrFile {
    url: String,
    filename: String,
    #[serde(default)]
    primary: bool,
}

/// Modrinth projesinden oyun surumune (ve istenirse yukleyiciye) uyan en yeni dosyayi sec.
async fn modrinth_file(
    id: &str,
    game_version: &str,
    loader: Option<&str>,
) -> Result<(String, String), String> {
    let url = format!("https://api.modrinth.com/v2/project/{id}/version");
    let gv = format!(r#"["{game_version}"]"#);
    let versions: Vec<MrVersion> = http()
        .get(&url)
        .query(&[("game_versions", gv), ("loaders", loaders_q(loader))])
        .send()
        .await
        .map_err(|e| format!("surum listesi alinamadi: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP {e}"))?
        .json()
        .await
        .unwrap_or_default();
    // Surum eslesmezse filtreyi at, en yeniyi al
    let versions = if versions.is_empty() {
        http()
            .get(&url)
            .query(&[("loaders", loaders_q(loader))])
            .send()
            .await
            .map_err(|e| format!("surum listesi alinamadi: {e}"))?
            .error_for_status()
            .map_err(|e| format!("HTTP {e}"))?
            .json()
            .await
            .map_err(|e| format!("surum listesi bozuk: {e}"))?
    } else {
        versions
    };
    let v = versions
        .into_iter()
        .find(|v| !v.files.is_empty())
        .ok_or("bu mod icin indirilebilir surum yok")?;
    let f = v
        .files
        .iter()
        .find(|f| f.primary)
        .or_else(|| v.files.first())
        .ok_or("dosya bulunamadi")?;
    Ok((f.url.clone(), f.filename.clone()))
}

fn loaders_q(loader: Option<&str>) -> String {
    match loader {
        // Bos dizi = tum yukleyiciler
        Some(l) => format!(r#"["{l}"]"#),
        None => "[]".into(),
    }
}

// ---------- CurseForge (Cloudflare Worker proxy uzerinden) ----------

const CF_API_BASE: &str = "https://fanet-cf-proxy.aksoy-ercan59.workers.dev";

#[derive(Deserialize)]
struct CfWrap<T> {
    data: T,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfMod {
    id: u64,
    slug: Option<String>,
    name: String,
    summary: Option<String>,
    download_count: Option<u64>,
    thumbs_up_count: Option<u64>,
    logo: Option<CfLogo>,
    #[serde(default)]
    authors: Vec<CfAuthor>,
    #[serde(default)]
    date_modified: Option<String>,
    #[serde(default)]
    categories: Vec<CfCategory>,
}
#[derive(Deserialize)]
struct CfAuthor {
    #[serde(default)]
    name: Option<String>,
}
#[derive(Deserialize)]
struct CfCategory {
    #[serde(default)]
    name: Option<String>,
}
#[derive(Deserialize)]
struct CfPaged<T> {
    data: T,
    #[serde(default)]
    pagination: CfPagination,
}
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfPagination {
    #[serde(default)]
    total_count: Option<u64>,
}

async fn curseforge_search(
    q: &str,
    kind: &str,
    sort: &str,
    page: u64,
) -> Result<SearchPage, String> {
    let Some(class_id) = (match kind {
        "mod" => Some("6"),
        "modpack" => Some("4471"),
        "resourcepack" => Some("12"),
        "shader" => Some("6552"),
        _ => None,
    }) else {
        return Ok(SearchPage {
            items: Vec::new(),
            total: 0,
        });
    };
    let sort_field = match sort {
        "downloads" => "6",
        "updated" => "3",
        _ => "2",
    };
    let r: CfPaged<Vec<CfMod>> = http()
        .get(format!("{CF_API_BASE}/v1/mods/search"))
        .query(&[
            ("gameId", "432"),
            ("classId", class_id),
            ("searchFilter", q),
            ("pageSize", "20"),
            ("index", (page * 20).to_string().as_str()),
            ("sortField", sort_field),
            ("sortOrder", "desc"),
        ])
        .send()
        .await
        .map_err(|e| format!("istek basarisiz: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP {e}"))?
        .json()
        .await
        .map_err(|e| format!("cevap cozulemedi: {e}"))?;
    Ok(SearchPage {
        total: r.pagination.total_count.unwrap_or(r.data.len() as u64),
        items: r
            .data
            .into_iter()
            .map(|m| ModSearchResult {
                platform: "curseforge".into(),
                id: m.id.to_string(),
                slug: m.slug.unwrap_or_default(),
                name: m.name,
                description: m.summary.unwrap_or_default(),
                downloads: m.download_count.unwrap_or(0),
                icon_url: m.logo.and_then(|i| i.thumbnail_url.or(i.url)),
                author: m
                    .authors
                    .into_iter()
                    .find_map(|a| a.name)
                    .filter(|a| !a.is_empty()),
                likes: None,
                updated: m.date_modified,
                categories: m
                    .categories
                    .into_iter()
                    .filter_map(|c| c.name)
                    .take(2)
                    .collect(),
                side: String::new(),
            })
            .collect(),
    })
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfLogo {
    thumbnail_url: Option<String>,
    url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfFile {
    id: u64,
    #[serde(default)]
    display_name: Option<String>,
    file_name: String,
    #[serde(default)]
    file_date: Option<String>,
    download_url: Option<String>,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    release_type: Option<u8>,
    #[serde(default)]
    download_count: Option<u64>,
}

/// CurseForge modundan oyun surumune uyan en yeni dosyayi sec.
async fn curseforge_file(id: &str, game_version: &str) -> Result<(String, String), String> {
    let url = format!("{CF_API_BASE}/v1/mods/{id}/files");
    let files: Vec<CfFile> = http()
        .get(&url)
        .query(&[("gameVersion", game_version)])
        .send()
        .await
        .map_err(|e| format!("dosya listesi alinamadi: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP {e}"))?
        .json::<CfWrap<Vec<CfFile>>>()
        .await
        .map_err(|e| format!("dosya listesi bozuk: {e}"))?
        .data;
    // Surum eslesmezse filtreyi at
    let files = if files.is_empty() {
        http()
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("dosya listesi alinamadi: {e}"))?
            .error_for_status()
            .map_err(|e| format!("HTTP {e}"))?
            .json::<CfWrap<Vec<CfFile>>>()
            .await
            .map_err(|e| format!("dosya listesi bozuk: {e}"))?
            .data
    } else {
        files
    };
    let f = files.into_iter().next().ok_or("uyumlu dosya bulunamadi")?;
    // Yeni CF dosyalarinda liste downloadUrl vermez; ayri endpoint'ten al
    let dl = match f.download_url.filter(|u| !u.is_empty()) {
        Some(u) => u,
        None => {
            let r: CfWrap<Option<String>> = http()
                .get(format!("{CF_API_BASE}/v1/mods/files/{}/download-url", f.id))
                .send()
                .await
                .map_err(|e| format!("indirme adresi alinamadi: {e}"))?
                .error_for_status()
                .map_err(|e| format!("HTTP {e}"))?
                .json()
                .await
                .map_err(|e| format!("indirme adresi bozuk: {e}"))?;
            r.data
                .filter(|u| !u.is_empty())
                .ok_or("Bu mod 3. parti indirmeye kapali (CurseForge sitesinden indir)")?
        }
    };
    Ok((dl, f.file_name))
}

// ---------- Indirme ----------

/// Secili ornegi modlar klasorune indirir. Dosya adini dondurur.
/// Proje ID guvenlik kontrolu: yol / sorgu enjeksiyonunu engeller.
fn valid_project_id(platform: &str, id: &str) -> Result<(), String> {
    let id = id.trim();
    if id.is_empty() || id.len() > 128 {
        return Err("gecersiz proje".into());
    }
    let ok = match platform {
        "curseforge" => id.chars().all(|c| c.is_ascii_digit()),
        "modrinth" => id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
        _ => return Err("bilinmeyen platform".into()),
    };
    if !ok {
        return Err("gecersiz proje".into());
    }
    Ok(())
}

/// Icerik turune gore (hedef alt klasor, izinli uzantilar).
fn target_for_kind(kind: Option<&str>) -> (&'static str, &'static [&'static str]) {
    match kind.unwrap_or("mod") {
        "resourcepack" => ("resourcepacks", &[".zip"]),
        "shader" => ("shaderpacks", &[".zip"]),
        "datapack" => ("datapacks", &[".zip"]),
        _ => ("mods", &[".jar"]),
    }
}

#[tauri::command]
pub async fn download_mod(
    app: tauri::AppHandle,
    profile_id: String,
    platform: String,
    project_id: String,
    game_version: String,
    kind: Option<String>,
) -> Result<String, String> {
    valid_project_id(&platform, &project_id)?;
    let (url, filename) = match platform.as_str() {
        "modrinth" => modrinth_file(&project_id, &game_version, None).await?,
        "curseforge" => curseforge_file(&project_id, &game_version).await?,
        _ => return Err("bilinmeyen platform".into()),
    };
    // Guven siniri: API'den gelen ad yol bileseni icermesin
    let fname = std::path::Path::new(&filename)
        .file_name()
        .ok_or("gecersiz dosya adi")?
        .to_string_lossy()
        .to_string();
    let (sub, exts) = target_for_kind(kind.as_deref());
    let low = fname.to_lowercase();
    if !exts.iter().any(|ext| low.ends_with(ext)) {
        return Err(format!("yalnizca {} kurulabilir", exts.join("/")));
    }
    let dir = instance_dir(&app, &profile_id)?.join(sub);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("{sub} klasoru olusturulamadi: {e}"))?;
    let dest = dir.join(&fname);
    dl_retry(&url, &dest).await?;
    Ok(fname)
}

// ---------- Proje detayi ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDetails {
    pub name: String,
    pub icon_url: Option<String>,
    pub author: Option<String>,
    pub summary: String,
    /// Uzun aciklama: Modrinth'te markdown, CurseForge'da HTML.
    pub body: String,
    pub body_markdown: bool,
    #[serde(default)]
    pub body_html: bool,
    pub downloads: u64,
    pub likes: Option<u64>,
    pub updated: Option<String>,
    pub categories: Vec<String>,
    pub side: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectVersion {
    pub vid: String,
    pub name: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub date: Option<String>,
    pub file_url: String,
    pub file_name: String,
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub downloads: u64,
}

#[derive(Deserialize)]
struct MrProject {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    downloads: Option<u64>,
    #[serde(default)]
    followers: Option<u64>,
    #[serde(default)]
    updated: Option<String>,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    client_side: Option<String>,
    #[serde(default)]
    server_side: Option<String>,
    #[serde(default)]
    icon_url: Option<String>,
}

#[derive(Deserialize)]
struct MrMember {
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    user: Option<MrUser>,
}

#[derive(Deserialize)]
struct MrUser {
    #[serde(default)]
    username: Option<String>,
}

#[derive(Deserialize)]
struct MrProjVersion {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    version_number: Option<String>,
    #[serde(default)]
    version_type: Option<String>,
    #[serde(default)]
    downloads: Option<u64>,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    loaders: Vec<String>,
    #[serde(default)]
    date_published: Option<String>,
    #[serde(default)]
    files: Vec<MrFile>,
}

/// Proje detayini getirir (detay ekrani icin).
#[tauri::command]
pub async fn project_details(platform: String, id: String) -> Result<ProjectDetails, String> {
    valid_project_id(&platform, &id)?;
    match platform.as_str() {
        "modrinth" => modrinth_details(&id).await,
        "curseforge" => curseforge_details(&id).await,
        _ => Err("bu platformda detay yok".into()),
    }
}

async fn curseforge_details(id: &str) -> Result<ProjectDetails, String> {
    let m: CfMod = http()
        .get(format!("{CF_API_BASE}/v1/mods/{id}"))
        .send()
        .await
        .map_err(|e| format!("istek basarisiz: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP {e}"))?
        .json::<CfWrap<CfMod>>()
        .await
        .map_err(|e| format!("cevap cozulemedi: {e}"))?
        .data;
    let html = match http()
        .get(format!("{CF_API_BASE}/v1/mods/{id}/description"))
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => resp
            .json::<CfWrap<String>>()
            .await
            .map(|w| w.data)
            .unwrap_or_default(),
        _ => String::new(),
    };
    let summary = m.summary.unwrap_or_default();
    let has_html = !html.trim().is_empty();
    Ok(ProjectDetails {
        name: m.name,
        icon_url: m.logo.and_then(|i| i.thumbnail_url.or(i.url)),
        author: m.authors.into_iter().find_map(|a| a.name).filter(|a| !a.is_empty()),
        summary: summary.clone(),
        body: if has_html { html } else { summary },
        body_markdown: false,
        body_html: has_html,
        downloads: m.download_count.unwrap_or(0),
        likes: m.thumbs_up_count,
        updated: m.date_modified,
        categories: m.categories.into_iter().filter_map(|c| c.name).take(4).collect(),
        side: String::new(),
    })
}

async fn modrinth_details(id: &str) -> Result<ProjectDetails, String> {
    let p: MrProject = http()
        .get(format!("https://api.modrinth.com/v2/project/{id}"))
        .send()
        .await
        .map_err(|e| format!("istek basarisiz: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP {e}"))?
        .json()
        .await
        .map_err(|e| format!("cevap cozulemedi: {e}"))?;
    // Yazar: sahip rolundeki uye (bulunamazsa bos)
    let mut author: Option<String> = None;
    if let Ok(resp) = http()
        .get(format!("https://api.modrinth.com/v2/project/{id}/members"))
        .send()
        .await
    {
        if let Ok(members) = resp.json::<Vec<MrMember>>().await {
            author = members
                .into_iter()
                .find_map(|m| {
                    if m.role.as_deref() == Some("Owner") {
                        m.user.and_then(|u| u.username)
                    } else {
                        None
                    }
                })
                .filter(|a| !a.is_empty());
        }
    }
    Ok(ProjectDetails {
        name: p.title.unwrap_or_default(),
        icon_url: p.icon_url,
        author,
        summary: p.description.unwrap_or_default(),
        body: p.body.unwrap_or_default(),
        body_markdown: true,
        body_html: false,
        downloads: p.downloads.unwrap_or(0),
        likes: p.followers,
        updated: p.updated,
        categories: p.categories.into_iter().take(4).collect(),
        side: mod_side(&p.client_side, &p.server_side),
    })
}

/// Proje surumlerini listeler (yeni once, en fazla 30).
#[tauri::command]
pub async fn project_versions(
    platform: String,
    id: String,
    game_version: Option<String>,
) -> Result<Vec<ProjectVersion>, String> {
    valid_project_id(&platform, &id)?;
    match platform.as_str() {
        "modrinth" => modrinth_versions(&id, game_version.as_deref()).await,
        "curseforge" => curseforge_versions(&id, game_version.as_deref()).await,
        _ => Err("bu platformda surum listesi yok".into()),
    }
}

async fn curseforge_versions(
    id: &str,
    game_version: Option<&str>,
) -> Result<Vec<ProjectVersion>, String> {
    let mut q: Vec<(&str, String)> = vec![("pageSize", "50".into())];
    if let Some(gv) = game_version.map(str::trim).filter(|s| !s.is_empty()) {
        q.push(("gameVersion", gv.to_string()));
    }
    let files: Vec<CfFile> = http()
        .get(format!("{CF_API_BASE}/v1/mods/{id}/files"))
        .query(&q)
        .send()
        .await
        .map_err(|e| format!("surum listesi alinamadi: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP {e}"))?
        .json::<CfWrap<Vec<CfFile>>>()
        .await
        .map_err(|e| format!("surum listesi bozuk: {e}"))?
        .data;
    Ok(files
        .into_iter()
        .map(|f| {
            let mut loaders = Vec::new();
            let mut game_versions = Vec::new();
            for tag in f.game_versions {
                match tag.as_str() {
                    "Forge" | "NeoForge" | "Fabric" | "Quilt" | "Rift" | "LiteLoader" => {
                        loaders.push(tag)
                    }
                    "Client" | "Server" => {}
                    _ => game_versions.push(tag),
                }
            }
            ProjectVersion {
                vid: f.id.to_string(),
                name: f
                    .display_name
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| f.file_name.clone()),
                game_versions,
                loaders,
                date: f.file_date,
                file_url: f.download_url.unwrap_or_default(),
                file_name: f.file_name,
                channel: match f.release_type {
                    Some(2) => "beta".into(),
                    Some(3) => "alpha".into(),
                    _ => "release".into(),
                },
                downloads: f.download_count.unwrap_or(0),
            }
        })
        .collect())
}

async fn modrinth_versions(
    id: &str,
    game_version: Option<&str>,
) -> Result<Vec<ProjectVersion>, String> {
    let mut q: Vec<(&str, String)> = Vec::new();
    if let Some(gv) = game_version.map(str::trim).filter(|s| !s.is_empty()) {
        q.push(("game_versions", format!(r#"["{gv}"]"#)));
    }
    let versions: Vec<MrProjVersion> = http()
        .get(format!("https://api.modrinth.com/v2/project/{id}/version"))
        .query(&q)
        .send()
        .await
        .map_err(|e| format!("surum listesi alinamadi: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP {e}"))?
        .json()
        .await
        .map_err(|e| format!("surum listesi bozuk: {e}"))?;
    Ok(versions
        .into_iter()
        .take(200)
        .filter_map(|v| {
            let f = v.files.iter().find(|f| f.primary).or_else(|| v.files.first())?;
            Some(ProjectVersion {
                vid: v.id?,
                name: v
                    .version_number
                    .or(v.name)
                    .unwrap_or_else(|| "surum".into()),
                game_versions: v.game_versions,
                loaders: v.loaders,
                date: v.date_published,
                file_url: f.url.clone(),
                file_name: f.filename.clone(),
                channel: v.version_type.unwrap_or_else(|| "release".into()),
                downloads: v.downloads.unwrap_or(0),
            })
        })
        .collect())
}

/// Secili surum dosyasini ornege kurar. URL allowlist'ten gecer (dl_retry).
#[tauri::command]
pub async fn install_mod_file(
    app: tauri::AppHandle,
    profile_id: String,
    file_url: String,
    file_name: String,
    kind: Option<String>,
) -> Result<String, String> {
    let fname = std::path::Path::new(&file_name)
        .file_name()
        .ok_or("gecersiz dosya adi")?
        .to_string_lossy()
        .to_string();
    let (sub, exts) = target_for_kind(kind.as_deref());
    let low = fname.to_lowercase();
    if !exts.iter().any(|ext| low.ends_with(ext)) {
        return Err(format!("yalnizca {} kurulabilir", exts.join("/")));
    }
    let dir = instance_dir(&app, &profile_id)?.join(sub);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("{sub} klasoru olusturulamadi: {e}"))?;
    let dest = dir.join(&fname);
    dl_retry(&file_url, &dest).await?;
    Ok(fname)
}

/// Fabric ornegine Iris + Sodium kurar (shader destegi). Indirilen dosya adlarini dondurur.
#[tauri::command]
pub async fn install_shaders(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<Vec<String>, String> {
    let profiles = crate::read_profiles(&app)?;
    let p = profiles
        .iter()
        .find(|p| p.id == profile_id)
        .ok_or("profil bulunamadi")?
        .clone();
    if p.loader != "fabric" {
        return Err("Saderler (Iris) yalnizca Fabric orneklerinde calisir".into());
    }
    let mut done = Vec::new();
    for slug in ["sodium", "iris"] {
        let (url, filename) = modrinth_file(slug, &p.version, Some("fabric")).await?;
        let dir = instance_dir(&app, &p.id)?.join("mods");
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|e| format!("mods klasoru olusturulamadi: {e}"))?;
        let fname = std::path::Path::new(&filename)
            .file_name()
            .ok_or("gecersiz dosya adi")?
            .to_string_lossy()
            .to_string();
        dl_retry(&url, &dir.join(&fname)).await?;
        done.push(fname);
    }
    Ok(done)
}


#[cfg(test)]
mod tests {
    #[test]
    fn project_id_validation() {
        assert!(super::valid_project_id("curseforge", "238222").is_ok());
        assert!(super::valid_project_id("curseforge", "238222?x=1").is_err());
        assert!(super::valid_project_id("curseforge", "../123").is_err());
        assert!(super::valid_project_id("modrinth", "AANobbMI").is_ok());
        assert!(super::valid_project_id("modrinth", "sodium#frag").is_err());
        assert!(super::valid_project_id("other", "123").is_err());
    }

    #[test]
    fn content_target_dirs() {
        assert_eq!(super::target_for_kind(Some("mod")), ("mods", &[".jar"][..]));
        assert_eq!(super::target_for_kind(Some("shader")), ("shaderpacks", &[".zip"][..]));
        assert_eq!(super::target_for_kind(Some("resourcepack")), ("resourcepacks", &[".zip"][..]));
    }
}
