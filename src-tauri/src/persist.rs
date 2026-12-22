//! Keeping a mod's saved variant choices across disable/enable.
//!
//! 3DMigoto saves `persist` variables (outfit toggles, colours, menu
//! positions) in `d3dx_user.ini`, keyed by where they were declared:
//! `$\mods\<folder>\<file>.ini\<var>` for plain variables, or `$\<namespace>\<var>`
//! for mods that declare a namespace. All keys are lowercase. A disabled mod
//! isn't loaded, so the next time 3DMigoto writes the file its lines are
//! gone, and turning the mod back on starts it from its defaults. The app
//! copies a mod's lines when it turns the mod off and puts back any that are
//! missing when it turns the mod on again.

use crate::libs::declared_namespace;
use crate::mods::read_text;
use std::fs;
use std::path::Path;
use walkdir::WalkDir;

/// The key prefixes (lowercase) a mod's saved variables can have.
pub fn prefixes(mod_dir: &Path, folder: &str) -> Vec<String> {
    let mut out = vec![format!("$\\mods\\{}\\", folder.to_lowercase())];
    let walk = WalkDir::new(mod_dir).max_depth(6).into_iter();
    for e in walk.filter_entry(|e| e.depth() == 0 || !e.file_name().to_string_lossy().to_lowercase().starts_with("disabled")).filter_map(|e| e.ok()) {
        if !e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("ini")) {
            continue;
        }
        if let Some(ns) = declared_namespace(&read_text(e.path())) {
            let p = format!("$\\{}\\", ns.trim_matches('\\'));
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

fn key_of(line: &str) -> Option<String> {
    let (k, _) = line.split_once('=')?;
    let k = k.trim();
    k.starts_with('$').then(|| k.to_lowercase())
}

/// The mod's lines in `text` (a d3dx_user.ini).
pub fn take(text: &str, prefixes: &[String]) -> Vec<String> {
    text.lines()
        .filter(|l| key_of(l).is_some_and(|k| prefixes.iter().any(|p| k.starts_with(p.as_str()))))
        .map(|l| l.trim().to_string())
        .collect()
}

/// `text` with every line of `saved` whose key isn't there yet added to
/// `[Constants]`. `None` when nothing was missing.
pub fn restore(text: &str, saved: &[String]) -> Option<String> {
    let have: Vec<String> = text.lines().filter_map(key_of).collect();
    let missing: Vec<&String> = saved.iter().filter(|l| key_of(l).is_some_and(|k| !have.contains(&k))).collect();
    if missing.is_empty() {
        return None;
    }
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let at = match lines.iter().position(|l| l.trim().eq_ignore_ascii_case("[constants]")) {
        Some(i) => {
            // After the section's last line, before the next section.
            let end = lines[i + 1..].iter().position(|l| l.trim_start().starts_with('[')).map(|j| i + 1 + j).unwrap_or(lines.len());
            let mut at = end;
            while at > i + 1 && lines[at - 1].trim().is_empty() {
                at -= 1;
            }
            at
        }
        None => {
            lines.push("[Constants]".into());
            lines.len()
        }
    };
    for (n, l) in missing.into_iter().enumerate() {
        lines.insert(at + n, l.clone());
    }
    Some(lines.join(nl) + nl)
}

/// Copy the mod's lines out of d3dx_user.ini. Empty when the file or lines
/// aren't there.
pub fn snapshot(user_ini: &Path, mod_dir: &Path, folder: &str) -> Vec<String> {
    if !user_ini.exists() {
        return vec![];
    }
    take(&read_text(user_ini), &prefixes(mod_dir, folder))
}

/// Put saved lines back that d3dx_user.ini lost. Returns whether it wrote.
pub fn put_back(user_ini: &Path, saved: &[String]) -> std::io::Result<bool> {
    if saved.is_empty() {
        return Ok(false);
    }
    let text = if user_ini.exists() { read_text(user_ini) } else { String::new() };
    match restore(&text, saved) {
        Some(new) => fs::write(user_ini, new).map(|_| true),
        None => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USER: &str = "; AUTOMATICALLY GENERATED FILE - DO NOT EDIT\r\n[Constants]\r\n$\\zzmiv1\\first_run = 0\r\n$\\mods\\[ll] evelyn ultimate edition - gb release\\evelyn.ini\\top = 2\r\n$\\mods\\[ll] evelyn ultimate edition - gb release\\evelyn.ini\\outfit = 8\r\n$\\mods\\evelyn2\\x.ini\\a = 1\r\n$\\sunbringerracequeen\\tail = 1\r\n";

    #[test]
    fn takes_only_this_mods_lines() {
        let p = vec!["$\\mods\\[ll] evelyn ultimate edition - gb release\\".to_string()];
        assert_eq!(take(USER, &p).len(), 2);
        let ns = vec!["$\\sunbringerracequeen\\".to_string()];
        assert_eq!(take(USER, &ns), vec!["$\\sunbringerracequeen\\tail = 1"]);
    }

    #[test]
    fn restores_missing_lines_into_constants() {
        let saved = vec!["$\\mods\\[ll] evelyn ultimate edition - gb release\\evelyn.ini\\top = 2".to_string(), "$\\mods\\gone\\g.ini\\v = 3".to_string()];
        // 3DMigoto rewrote the file without the disabled mods.
        let after = "[Constants]\r\n$\\zzmiv1\\first_run = 0\r\n\r\n[Other]\r\nx = 1\r\n";
        let out = restore(after, &saved).unwrap();
        assert_eq!(
            out,
            "[Constants]\r\n$\\zzmiv1\\first_run = 0\r\n$\\mods\\[ll] evelyn ultimate edition - gb release\\evelyn.ini\\top = 2\r\n$\\mods\\gone\\g.ini\\v = 3\r\n\r\n[Other]\r\nx = 1\r\n"
        );
        // Nothing missing: no write, and values the game changed since win.
        assert!(restore(USER, &saved[..1]).is_none());
        assert!(restore(&USER.replace("top = 2", "top = 5"), &saved[..1]).is_none());
        // No file yet.
        assert_eq!(restore("", &saved[1..]).unwrap(), "[Constants]\n$\\mods\\gone\\g.ini\\v = 3\n");
    }

    #[test]
    fn namespace_prefixes() {
        let d = std::env::temp_dir().join(format!("zmm-persist-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.as_path().join("a.ini"), "namespace = SunbringerRaceQueen\n[KeyX]\n").unwrap();
        fs::create_dir(d.join("DISABLED_old")).unwrap();
        fs::write(d.join("DISABLED_old").join("b.ini"), "namespace = old\n").unwrap();
        assert_eq!(prefixes(&d, "Sunbringer"), vec!["$\\mods\\sunbringer\\".to_string(), "$\\sunbringerracequeen\\".to_string()]);
        fs::remove_dir_all(&d).ok();
    }
}
