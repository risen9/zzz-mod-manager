//! Finding the Zenless Zone Zero install and its version, to notice game
//! patches (which often break character mods until they're fixed or updated).

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const EXE: &str = "ZenlessZoneZero.exe";

/// The game folder (the one with ZenlessZoneZero.exe): the setting if given,
/// else what the XXMI Launcher has on record for ZZMI.
pub fn find_folder(setting: Option<&str>, zzmi_root: &Path) -> Option<PathBuf> {
    if let Some(s) = setting.filter(|s| !s.trim().is_empty()) {
        let p = PathBuf::from(s);
        return p.join(EXE).is_file().then_some(p);
    }
    let launcher = zzmi_root.parent()?;
    for name in ["XXMI Launcher Config.json", "XXMI Launcher Config.JSON"] {
        let Ok(text) = std::fs::read_to_string(launcher.join(name)) else { continue };
        let Ok(json) = serde_json::from_str::<Value>(&text) else { continue };
        // The ZZMI section is preferred; any "game_folder" holding the exe will do.
        let mut found = vec![];
        collect_game_folders(&json, false, &mut found);
        found.sort_by_key(|(zz, _)| !zz);
        if let Some((_, p)) = found.into_iter().find(|(_, p)| p.join(EXE).is_file()) {
            return Some(p);
        }
    }
    None
}

fn collect_game_folders(v: &Value, in_zzmi: bool, out: &mut Vec<(bool, PathBuf)>) {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                let zz = in_zzmi || k.eq_ignore_ascii_case("ZZMI");
                if k.to_lowercase().contains("game_folder")
                    && let Some(s) = val.as_str()
                    && !s.is_empty()
                {
                    out.push((zz, PathBuf::from(s)));
                }
                collect_game_folders(val, zz, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| collect_game_folders(x, in_zzmi, out)),
        _ => {}
    }
}

/// "2.4.0" from the game's config.ini, or failing that the exe's modified
/// time as a stand-in that still changes with each patch.
pub fn version(folder: &Path) -> Option<String> {
    for dir in [folder.to_path_buf(), folder.parent().map(Path::to_path_buf).unwrap_or_default()] {
        if let Ok(text) = std::fs::read_to_string(dir.join("config.ini")) {
            for line in text.lines() {
                if let Some((k, v)) = line.split_once('=')
                    && k.trim().eq_ignore_ascii_case("game_version")
                    && !v.trim().is_empty()
                {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    let t = std::fs::metadata(folder.join(EXE)).and_then(|m| m.modified()).ok()?;
    let secs = t.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs();
    Some(format!("build {secs}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_folder_and_version() {
        let root = std::env::temp_dir().join(format!("zmm-game-{}", uuid::Uuid::new_v4()));
        let game = root.join("ZenlessZoneZero Game");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join(EXE), "x").unwrap();
        std::fs::write(game.join("config.ini"), "[General]\ngame_version=2.4.0\n").unwrap();
        let zzmi = root.join("Launcher").join("ZZMI");
        std::fs::create_dir_all(&zzmi).unwrap();
        let cfg = serde_json::json!({"Importers": {"WWMI": {"Importer": {"game_folder": "C:/nope"}}, "ZZMI": {"Importer": {"game_folder": game.to_string_lossy()}}}});
        std::fs::write(root.join("Launcher").join("XXMI Launcher Config.json"), cfg.to_string()).unwrap();
        let f = find_folder(None, &zzmi).unwrap();
        assert_eq!(f, game);
        assert_eq!(version(&f).as_deref(), Some("2.4.0"));
        assert!(find_folder(Some("/does/not/exist"), &zzmi).is_none());
        std::fs::remove_dir_all(root).ok();
    }
}
