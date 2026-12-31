use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JavaInfo {
    pub path: String,
    pub version: String,
    pub major: u32,
}

/// `java -version` ciktisindan major surumu coz (orn: 21.0.4, 17.0.11, 1.8.0_422).
fn parse_major(output: &str) -> Option<(String, u32)> {
    // stderr'de ilk satir: openjdk version "21.0.4" ...
    for line in output.lines() {
        if let Some(start) = line.find('"') {
            let rest = &line[start + 1..];
            if let Some(end) = rest.find('"') {
                let ver = rest[..end].to_string();
                let major = if ver.starts_with("1.8") {
                    8
                } else {
                    ver.split('.').next()?.parse::<u32>().ok()?
                };
                return Some((ver, major));
            }
        }
    }
    None
}

fn check_java(path: &str) -> Option<JavaInfo> {
    let mut cmd = Command::new(path);
    cmd.arg("-version");
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().ok()?;
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let combined = format!("{stderr}\n{stdout}");
    let (version, major) = parse_major(&combined)?;
    Some(JavaInfo {
        path: path.to_string(),
        version,
        major,
    })
}

/// Aday java yollari: PATH + yaygin kurulum klasorleri (Windows).
fn candidate_paths() -> Vec<String> {
    let mut v = vec!["java".to_string()];

    // JAVA_HOME
    if let Ok(home) = std::env::var("JAVA_HOME") {
        let p = PathBuf::from(home).join("bin").join("java.exe");
        v.push(p.to_string_lossy().to_string());
    }

    // Yaygin Windows konumlari
    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into());
    let pf86 = std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| "C:\\Program Files (x86)".into());
    for base in [pf, pf86] {
        for sub in [
            "Java",
            "Eclipse Adoptium",
            "Microsoft\\jdk-21",
            "Microsoft\\jdk-17",
            "Zulu",
        ] {
            let dir = PathBuf::from(&base).join(sub);
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for e in entries.flatten() {
                    let exe = e.path().join("bin").join("java.exe");
                    if exe.exists() {
                        v.push(exe.to_string_lossy().to_string());
                    }
                }
            }
        }
    }
    v
}

fn detect_java_sync() -> Vec<JavaInfo> {
    let mut found = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for cand in candidate_paths() {
        if !seen.insert(cand.clone()) {
            continue;
        }
        if let Some(info) = check_java(&cand) {
            found.push(info);
        }
    }
    // En yeni once
    found.sort_by_key(|j| std::cmp::Reverse(j.major));
    found
}

#[tauri::command]
pub async fn detect_java() -> Vec<JavaInfo> {
    tokio::task::spawn_blocking(detect_java_sync)
        .await
        .unwrap_or_default()
}

/// Istenen major surume uygun ilk java'yi sec (orn: MC 1.21 -> 21, 1.20.5+ -> 17/21, eski -> 8/17).
/// Uygun yoksa Err(gereken major) — rastgele Java ile anlasilmaz crash yerine net hata.
pub fn pick_java_for_minecraft(mc_version: &str, javas: &[JavaInfo]) -> Result<JavaInfo, u32> {
    let required = required_major(mc_version);
    javas
        .iter()
        .find(|j| j.major == required)
        .or_else(|| javas.iter().find(|j| j.major > required))
        .cloned()
        .ok_or(required)
}

/// MC surumu icin gereken Java major'u (tek kural, her yer buradan okur).
pub fn required_major(mc_version: &str) -> u32 {
    if mc_version.starts_with("1.21")
        || mc_version.starts_with("1.20.5")
        || mc_version.starts_with("1.20.6")
    {
        21
    } else if mc_version.starts_with("1.20")
        || mc_version.starts_with("1.19")
        || mc_version.starts_with("1.18")
        || mc_version.starts_with("1.17")
    {
        17
    } else if mc_version.starts_with("1.16") {
        16
    } else {
        8
    }
}

fn find_file(dir: &std::path::Path, name: &str, depth: u8) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let rd = fs::read_dir(dir).ok()?;
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find_file(&p, name, depth - 1) {
                return Some(f);
            }
        } else if e.file_name().to_string_lossy().eq_ignore_ascii_case(name) {
            return Some(p);
        }
    }
    None
}

/// Fanet'in daha once indirdigi Java (fanet/java/<major>/ altinda ara).
fn owned_java(app: &tauri::AppHandle, major: u32) -> Option<JavaInfo> {
    let base = crate::minecraft::fanet_root(app)
        .ok()?
        .join("java")
        .join(major.to_string());
    let exe = find_file(&base, "java.exe", 4)?;
    check_java(&exe.to_string_lossy()).filter(|j| j.major == major)
}

/// Adoptium Temurin JRE indirip acar (Windows x64).
/// shortcut: yalnizca Windows x64 desteklenir (projenin hedef platformu).
async fn download_java(app: &tauri::AppHandle, major: u32) -> Result<JavaInfo, String> {
    let url = format!(
        "https://api.adoptium.net/v3/binary/latest/{major}/ga/windows/x64/jre/hotspot/normal/eclipse"
    );
    let dir = crate::minecraft::fanet_root(app)?
        .join("java")
        .join(major.to_string());
    fs::create_dir_all(&dir).map_err(|e| format!("java klasoru olusturulamadi: {e}"))?;
    let zip_path = dir.join("temurin.zip");
    crate::minecraft::dl_retry(&url, &zip_path)
        .await
        .map_err(|e| format!("Java {major} indirilemedi: {e}"))?;
    let file = fs::File::open(&zip_path).map_err(|e| format!("zip acilamadi: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| format!("Java {major} paketi bozuk"))?;
    let mut left = crate::minecraft::UNZIP_CAP_BYTES;
    for i in 0..zip.len() {
        let mut e = zip
            .by_index(i)
            .map_err(|e| format!("paket okunamadi: {e}"))?;
        let Some(path) = e.enclosed_name() else {
            continue;
        };
        let dest = dir.join(&path);
        if e.is_dir() {
            fs::create_dir_all(&dest).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
        } else {
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("klasor olusturulamadi: {e}"))?;
            }
            let mut out = fs::File::create(&dest).map_err(|e| format!("yazilamadi: {e}"))?;
            crate::minecraft::copy_capped(&mut e, &mut out, &mut left)
                .map_err(|e| format!("kopyalanamadi: {e}"))?;
        }
    }
    let _ = fs::remove_file(&zip_path);
    let exe = find_file(&dir, "java.exe", 4).ok_or("pakette java.exe bulunamadi")?;
    let info = check_java(&exe.to_string_lossy()).ok_or("indirilen Java calismadi")?;
    if info.major != major {
        return Err(format!(
            "yanlis Java indi (beklenen {major}, gelen {})",
            info.major
        ));
    }
    Ok(info)
}

/// MC surumu icin Java'yi hazirla: kurulu varsa onu, yoksa indir.
/// Ozel yol (Ayarlar) launcher tarafinda oncelikli kalir; buraya dusmez.
pub async fn ensure_java_for(
    app: &tauri::AppHandle,
    mc_version: &str,
) -> Result<JavaInfo, String> {
    let major = required_major(mc_version);
    let javas = detect_java().await;
    if let Some(j) = javas
        .iter()
        .find(|j| j.major == major)
        .or_else(|| javas.iter().find(|j| j.major > major))
        .cloned()
    {
        return Ok(j);
    }
    if let Some(j) = owned_java(app, major) {
        return Ok(j);
    }
    download_java(app, major).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn majors() {
        assert_eq!(required_major("1.21.4"), 21);
        assert_eq!(required_major("1.20.5"), 21);
        assert_eq!(required_major("1.20.1"), 17);
        assert_eq!(required_major("1.18.2"), 17);
        assert_eq!(required_major("1.16.5"), 16);
        assert_eq!(required_major("1.12.2"), 8);
    }
}
