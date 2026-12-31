use serde::Deserialize;
use std::fs;

use crate::java::{detect_java as detect_all, pick_java_for_minecraft};
use crate::minecraft::{
    dl_retry, http, libraries_dir, load_package_raw, maven_path, rule_allows, version_dir,
    VersionPackage,
};

// ---------- Fabric / Forge yukleyici kurulumu ----------
// Fabric: meta.fabricmc.net'ten inheritsFrom'lu paket JSON'u + maven kutuphaneleri.
// Forge: resmi installer'i Java ile headless calistirir (modern surumler, 1.17+).

/// Fabric meta: /v2/versions/loader/{game} cevabinin kullandigimiz kismi
#[derive(Deserialize)]
struct FabricEntry {
    loader: FabricLoader,
}
#[derive(Deserialize)]
struct FabricLoader {
    version: String,
    #[serde(default)]
    stable: bool,
}

pub(crate) async fn install_fabric(
    app: &tauri::AppHandle,
    game_version: &str,
    pack_loader: Option<&str>,
) -> Result<String, String> {
    // 1) Yukleyici surumu: paket belirtmisse onu kullan, yoksa stabil olan (liste yeniden eski sirali)
    let loader_ver = match pack_loader {
        Some(v) => v.to_string(),
        None => {
            let entries: Vec<FabricEntry> = http()
                .get(format!(
                    "https://meta.fabricmc.net/v2/versions/loader/{game_version}"
                ))
                .send()
                .await
                .map_err(|e| format!("fabric surumleri alinamadi: {e}"))?
                .error_for_status()
                .map_err(|_| format!("{game_version} icin fabric destegi yok"))?
                .json()
                .await
                .map_err(|e| format!("fabric cevabi bozuk: {e}"))?;
            entries
                .iter()
                .find(|e| e.loader.stable)
                .or_else(|| entries.first())
                .ok_or_else(|| format!("{game_version} icin fabric yok"))?
                .loader
                .version
                .clone()
        }
    };

    // 2) Hazir paket JSON'u (inheritsFrom = vanilla surumu)
    let pkg: VersionPackage = http()
        .get(format!(
            "https://meta.fabricmc.net/v2/versions/loader/{game_version}/{loader_ver}/profile/json"
        ))
        .send()
        .await
        .map_err(|e| format!("fabric paketi alinamadi: {e}"))?
        .error_for_status()
        .map_err(|e| format!("fabric paketi alinamadi: {e}"))?
        .json()
        .await
        .map_err(|e| format!("fabric paketi bozuk: {e}"))?;

    // 3) Kutuphaneleri indir (name+url maven stili; dosya varsa atla)
    // ponytail: SHA1 dogrulamasi yok — dl_retry gecici hatalari eder,
    // bozuk-jar-diskte-kaldi durumunda hash kontrolu eklenir.
    let libs = libraries_dir(app)?;
    for lib in &pkg.libraries {
        if !rule_allows(&lib.rules) {
            continue;
        }
        let Some(base) = &lib.url else { continue };
        let rel = maven_path(&lib.name)?;
        let dest = libs.join(&rel);
        if dest.exists() {
            continue;
        }
        dl_retry(&format!("{base}{rel}"), &dest).await?;
    }

    // 4) Paket JSON'unu kaydet — launcher load_package ile vanilla'ya birlestirir
    let id = pkg.id.clone();
    let dir = version_dir(app, &id)?;
    fs::create_dir_all(&dir).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
    fs::write(
        dir.join(format!("{id}.json")),
        serde_json::to_string_pretty(&pkg).map_err(|e| format!("json yazilamadi: {e}"))?,
    )
    .map_err(|e| format!("paket json yazilamadi: {e}"))?;
    Ok(id)
}

pub(crate) async fn install_forge(
    app: &tauri::AppHandle,
    game_version: &str,
    pack_forge: Option<&str>,
) -> Result<String, String> {
    let root = crate::minecraft::fanet_root(app)?;

    // 1) Paketin forge surumu; yoksa onerilen (o da yoksa en yeni)
    let forge_ver = match pack_forge {
        Some(v) => v.to_string(),
        None => {
            let promos: serde_json::Value = http()
                .get("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json")
                .send()
                .await
                .map_err(|e| format!("forge surumleri alinamadi: {e}"))?
                .error_for_status()
                .map_err(|e| format!("forge surumleri alinamadi: {e}"))?
                .json()
                .await
                .map_err(|e| format!("forge cevabi bozuk: {e}"))?;
            promos
                .get("promos")
                .and_then(|p| {
                    p.get(format!("{game_version}-recommended"))
                        .or_else(|| p.get(format!("{game_version}-latest")))
                })
                .and_then(|v| v.as_str())
                .ok_or_else(|| format!("{game_version} icin forge yok"))?
                .to_string()
        }
    };

    // 2) Installer'i indir
    let tmp_dir = root.join("tmp");
    fs::create_dir_all(&tmp_dir).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
    let installer = tmp_dir.join(format!("forge-{game_version}-{forge_ver}-installer.jar"));
    let url = format!(
        "https://maven.minecraftforge.net/net/minecraftforge/forge/{game_version}-{forge_ver}/forge-{game_version}-{forge_ver}-installer.jar"
    );
    dl_retry(&url, &installer).await?;

    // 3) Java sec ve installer'i headless calistir
    let javas = detect_all().await;
    let java = pick_java_for_minecraft(game_version, &javas).map_err(|required| {
        format!(
            "forge installer icin Java {required}+ gerekli. Java kurun veya Ayarlar'dan java yolu secin."
        )
    })?;
    let out = tokio::time::timeout(std::time::Duration::from_secs(600), async {
        tokio::process::Command::new(&java.path)
            .arg("-jar")
            .arg(&installer)
            .arg("--installClient")
            .arg(&root)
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

    // 4) Installer'in olusturdugu surumu bul (versions/{game}-forge*)
    let versions_dir = root.join("versions");
    let prefix = format!("{game_version}-forge");
    let mut found: Option<String> = None;
    for entry in fs::read_dir(&versions_dir).map_err(|e| format!("versions okunamadi: {e}"))? {
        let Ok(e) = entry else { continue };
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with(&prefix)
            && e.path().join(format!("{name}.json")).exists()
            && load_package_raw(&app, &name).is_ok()
        {
            found = Some(name);
            break;
        }
    }
    found.ok_or_else(|| {
        "forge kurulumu tamamlandi ama surum bulunamadi (eski forge destegi yok)".to_string()
    })
}

/// Profilin yukleyicisini kurar (fabric/forge) ve profili guncelleyip dondurur.
/// Vanilla profiller reddedilir — onlar icin kurulum gerekmez.
#[tauri::command]
pub async fn install_loader(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<crate::Profile, String> {
    let mut profiles = crate::read_profiles(&app)?;
    let Some(i) = profiles.iter().position(|p| p.id == profile_id) else {
        return Err("profil bulunamadi".into());
    };
    let (game_version, loader) = (profiles[i].version.clone(), profiles[i].loader.clone());
    let id = match loader.as_str() {
        "fabric" => install_fabric(&app, &game_version, None).await?,
        "forge" => install_forge(&app, &game_version, None).await?,
        _ => return Err("vanilla profil icin yukleyici kurulumu gerekmiyor".into()),
    };
    profiles[i].loader_version = Some(id);
    let updated = profiles[i].clone();
    crate::write_profiles(&app, &profiles)?;
    Ok(updated)
}
