//! Extracting mod archives and finding the ZZMI mod folders inside them.

use anyhow::{Context, Result, anyhow, bail};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use walkdir::WalkDir;

const ARCHIVE_EXTS: &[&str] = &["zip", "7z", "rar"];

fn ext_of(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn is_archive(p: &Path) -> bool {
    ARCHIVE_EXTS.contains(&ext_of(p).as_str())
}

/// Extract `archive` into `dest`, then extract any archives nested inside it
/// (many mods ship a zip of zips, one per option).
pub fn extract_recursive(archive: &Path, dest: &Path) -> Result<()> {
    extract_one(archive, dest)?;
    for _ in 0..3 {
        let nested: Vec<PathBuf> = WalkDir::new(dest)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file() && is_archive(e.path()))
            .map(|e| e.into_path())
            .collect();
        if nested.is_empty() {
            break;
        }
        for n in nested {
            let stem = n.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let target = n.parent().unwrap_or(dest).join(stem);
            extract_one(&n, &target)?;
            fs::remove_file(&n).ok();
        }
    }
    Ok(())
}

fn extract_one(archive: &Path, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    match ext_of(archive).as_str() {
        "zip" => {
            let f = fs::File::open(archive)?;
            let mut z = zip::ZipArchive::new(f).context("not a valid zip file")?;
            for i in 0..z.len() {
                let mut entry = z.by_index(i)?;
                let Some(rel) = entry.enclosed_name() else { continue };
                let out = dest.join(rel);
                if entry.is_dir() {
                    fs::create_dir_all(&out)?;
                } else {
                    if let Some(p) = out.parent() {
                        fs::create_dir_all(p)?;
                    }
                    let mut w = fs::File::create(&out)?;
                    std::io::copy(&mut entry, &mut w)?;
                }
            }
        }
        "7z" => {
            sevenz_rust2::decompress_file(archive, dest).map_err(|e| anyhow!("7z extraction failed: {e}"))?;
            ensure_contained(dest)?;
        }
        "rar" => {
            let mut a = unrar::Archive::new(archive)
                .open_for_processing()
                .map_err(|e| anyhow!("rar open failed: {e}"))?;
            while let Some(header) = a.read_header().map_err(|e| anyhow!("rar read failed: {e}"))? {
                let rel = header.entry().filename.clone();
                if !is_safe_relative(&rel) {
                    a = header.skip().map_err(|e| anyhow!("{e}"))?;
                    continue;
                }
                a = if header.entry().is_file() {
                    if let Some(p) = dest.join(&rel).parent() {
                        fs::create_dir_all(p)?;
                    }
                    // Extract relative to `dest` (not to an explicit file path) so
                    // RAR5 file references can find the earlier file they copy.
                    header.extract_with_base(dest).map_err(|e| anyhow!("rar extract failed: {e}"))?
                } else {
                    header.skip().map_err(|e| anyhow!("{e}"))?
                };
            }
        }
        other => bail!("unsupported archive type: .{other}"),
    }
    Ok(())
}

fn is_safe_relative(p: &Path) -> bool {
    !p.is_absolute() && p.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

/// Defence in depth for extractors we don't control: nothing may escape `dest`.
fn ensure_contained(dest: &Path) -> Result<()> {
    let root = dest.canonicalize()?;
    for e in WalkDir::new(dest).into_iter().filter_map(|e| e.ok()) {
        if !e.path().canonicalize()?.starts_with(&root) {
            bail!("archive tried to write outside its folder");
        }
    }
    Ok(())
}

/// One installable choice found in an archive: a folder holding a mod's .ini.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModOption {
    /// Folder inside the archive ("" for the archive root).
    pub label: String,
    /// The .ini files directly in that folder.
    pub inis: Vec<String>,
    /// Shader replacement files in a `ShaderFixes` folder inside it, which
    /// go to ZZMI\ShaderFixes (e.g. censor removers). 0 for normal mods.
    #[serde(default)]
    pub shader_fixes: usize,
    pub file_count: usize,
    pub size: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub options: Vec<ModOption>,
    /// DLLs/EXEs etc. that we deliberately don't install automatically.
    pub ignored: Vec<String>,
}

/// True for .ini files 3DMigoto would load (not desktop.ini, not DISABLED*).
pub fn is_mod_ini(name: &str) -> bool {
    let l = name.to_lowercase();
    l.ends_with(".ini") && l != "desktop.ini" && !l.starts_with("disabled")
}

/// True for a folder named ShaderFixes (3DMigoto's shader replacement folder).
pub fn is_shader_fixes_dir(name: &str) -> bool {
    name.eq_ignore_ascii_case("ShaderFixes")
}

/// Find mod folders: every folder that directly holds a loadable .ini (or a
/// ShaderFixes folder with files in it) and whose parent folders don't. Each one is an option the user can pick
/// (most archives have one; variant packs have several).
pub fn scan(staging: &Path) -> Result<ScanResult> {
    let mut with_ini: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut ignored = vec![];
    for e in WalkDir::new(staging).into_iter().filter_map(|e| e.ok()) {
        if !e.file_type().is_file() {
            continue;
        }
        let rel = e.path().strip_prefix(staging)?.to_path_buf();
        let name = rel.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let folder = rel.parent().map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        let parent_name = rel.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if is_mod_ini(&name) {
            with_ini.entry(folder).or_default().push(name);
        } else if is_shader_fixes_dir(&parent_name) {
            // ShaderFixes/x.txt makes the folder holding ShaderFixes a mod.
            let holder = rel.parent().and_then(|p| p.parent()).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            with_ini.entry(holder).or_default();
        } else if ["dll", "exe", "asi", "bat", "cmd", "ps1"].contains(&ext_of(&rel).as_str()) {
            ignored.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
    let roots: Vec<String> = with_ini
        .keys()
        .filter(|f| !with_ini.keys().any(|other| other != *f && is_ancestor(other, f)))
        .cloned()
        .collect();
    let mut options = vec![];
    for label in roots {
        let dir = if label.is_empty() { staging.to_path_buf() } else { staging.join(&label) };
        let (mut size, mut file_count, mut shader_fixes) = (0, 0, 0);
        for e in WalkDir::new(&dir).into_iter().filter_map(|e| e.ok()).filter(|e| e.file_type().is_file()) {
            size += e.metadata().map(|m| m.len()).unwrap_or(0);
            file_count += 1;
            if e.path().parent().and_then(|p| p.file_name()).is_some_and(|n| is_shader_fixes_dir(&n.to_string_lossy())) {
                shader_fixes += 1;
            }
        }
        let mut inis = with_ini[&label].clone();
        inis.sort();
        options.push(ModOption { label, inis, shader_fixes, file_count, size });
    }
    Ok(ScanResult { options, ignored })
}

/// "" is the ancestor of everything; "a" is the ancestor of "a/b".
fn is_ancestor(a: &str, b: &str) -> bool {
    a.is_empty() && !b.is_empty() || b.starts_with(&format!("{a}/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn zip_roundtrip_and_scan() {
        let tmp = std::env::temp_dir().join(format!("zmm-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let zpath = tmp.join("m.zip");
        {
            let f = fs::File::create(&zpath).unwrap();
            let mut z = zip::ZipWriter::new(f);
            let o = zip::write::SimpleFileOptions::default();
            for name in [
                "Red/EllenRed.ini",
                "Red/Toggles/extra.ini",
                "Red/EllenBody.ib",
                "Blue/EllenBlue.ini",
                "Blue/DISABLED_old.ini",
                "Blue/tex.dds",
                "readme.txt",
                "tool/helper.exe",
                "Docs/desktop.ini",
            ] {
                z.start_file(name, o).unwrap();
                z.write_all(b"x").unwrap();
            }
            z.finish().unwrap();
        }
        let out = tmp.join("out");
        extract_recursive(&zpath, &out).unwrap();
        let s = scan(&out).unwrap();
        let labels: Vec<&str> = s.options.iter().map(|o| o.label.as_str()).collect();
        assert_eq!(labels, vec!["Blue", "Red"]);
        assert_eq!(s.options[1].file_count, 3);
        assert_eq!(s.options[0].inis, vec!["EllenBlue.ini".to_string()]);
        assert_eq!(s.ignored, vec!["tool/helper.exe".to_string()]);
        fs::remove_dir_all(&tmp).ok();
    }

    /// RAR5 archives made with "save identical files as references" store
    /// duplicates as links to an earlier file (GameBanana mods use this).
    /// Windows only: on other systems the unrar crate resolves the link
    /// against the working directory. CI runs this on Windows.
    #[cfg(windows)]
    #[test]
    fn rar_file_references() {
        let tmp = std::env::temp_dir().join(format!("zmm-test-{}", uuid::Uuid::new_v4()));
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/file-reference.rar");
        extract_recursive(&src, &tmp).unwrap();
        let a = fs::read(tmp.join("Evelyn/a.dds")).unwrap();
        assert_eq!(a.len(), 200_000);
        assert_eq!(fs::read(tmp.join("Evelyn/sub/a_copy.dds")).unwrap(), a);
        assert_eq!(scan(&tmp).unwrap().options.len(), 1);
        fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn root_ini_wins() {
        let tmp = std::env::temp_dir().join(format!("zmm-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(tmp.join("sub")).unwrap();
        fs::write(tmp.join("Mod.ini"), "x").unwrap();
        fs::write(tmp.join("sub/Other.ini"), "x").unwrap();
        let s = scan(&tmp).unwrap();
        assert_eq!(s.options.len(), 1);
        assert_eq!(s.options[0].label, "");
        fs::remove_dir_all(&tmp).ok();
    }
}
