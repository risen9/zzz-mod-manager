//! Shared libraries other mods call into (RabbitFX, ORFix, SlotFix, ...).
//!
//! 3DMigoto mods reach code in another .ini through its namespace:
//! `run = CommandList\RabbitFX\Run` calls the `[CommandListRun]` section of
//! the .ini that declares `namespace = RabbitFX`. When no loaded .ini
//! declares that namespace the call silently does nothing and the mod looks
//! broken; when two do, 3DMigoto reports a duplicate namespace. Both are easy
//! to spot from the .ini text alone.

use crate::archive;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Libraries people know by name, with where to get them.
const KNOWN: &[(&str, &str, Option<i64>)] = &[
    ("rabbitfx", "RabbitFX", Some(531649)),
    ("orfix", "ORFix", None),
    ("slotfix", "SlotFix", None),
    ("texfx", "TexFX", None),
];

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LibIssue {
    /// "missing" or "duplicate".
    pub kind: String,
    /// Namespace as written, e.g. "RabbitFX" or "global\ORFix".
    pub namespace: String,
    /// Friendly name ("RabbitFX").
    pub name: String,
    /// GameBanana mod id of the library when known.
    pub gamebanana_id: Option<i64>,
    /// Missing: the mods that need it. Duplicate: the mods that each load it.
    pub mods: Vec<String>,
}

fn strip_comment(l: &str) -> &str {
    l.split(';').next().unwrap_or("")
}

/// `namespace = X` declared by an .ini, lowercased.
pub fn declared_namespace(ini: &str) -> Option<String> {
    ini.lines().find_map(|l| {
        let (k, v) = strip_comment(l).split_once('=')?;
        (k.trim().eq_ignore_ascii_case("namespace") && !v.trim().is_empty()).then(|| v.trim().replace('/', "\\").to_lowercase())
    })
}

/// Namespaces an .ini calls into: `CommandList\NS\Name` / `Resource\NS\Name`
/// in values, as (lowercase key, as written).
pub fn referenced_namespaces(ini: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for line in ini.lines() {
        let l = strip_comment(line);
        let Some((_, value)) = l.split_once('=') else { continue };
        for token in value.split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')') {
            let lower = token.to_lowercase();
            let rest = ["commandlist\\", "resource\\"].iter().find_map(|p| lower.starts_with(p).then(|| &token[p.len()..]));
            let Some(rest) = rest else { continue };
            // Everything before the last segment is the namespace.
            let Some((ns, name)) = rest.rsplit_once('\\') else { continue };
            // Path-style namespaces (".ini" in them) are another file's implicit name; skip.
            if ns.is_empty() || name.is_empty() || ns.to_lowercase().contains(".ini") {
                continue;
            }
            out.entry(ns.to_lowercase()).or_insert_with(|| ns.to_string());
        }
    }
    out
}

fn friendly(ns_lower: &str, written: &str) -> (String, Option<i64>) {
    let last = ns_lower.rsplit('\\').next().unwrap_or(ns_lower);
    KNOWN
        .iter()
        .find(|(k, _, _)| *k == last)
        .map(|(_, n, id)| (n.to_string(), *id))
        .unwrap_or_else(|| (written.rsplit('\\').next().unwrap_or(written).to_string(), None))
}

/// Loadable .ini files under a folder, skipping DISABLED* and shader caches.
fn inis_under(dir: &Path) -> Vec<PathBuf> {
    WalkDir::new(dir)
        .into_iter()
        .filter_entry(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            e.depth() == 0 || !(n.starts_with("disabled") || n == "shadercache" || n == "shaderfixes")
        })
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && archive::is_mod_ini(&e.file_name().to_string_lossy()))
        .map(|e| e.into_path())
        .collect()
}

/// Check every enabled mod. `mods` is (mod id, mod folder) for enabled mods;
/// `core` is the ZZMI folder outside Mods (its own .ini files count as declared).
pub fn check(core: &[PathBuf], mods: &[(String, PathBuf)], read: impl Fn(&Path) -> String) -> Vec<LibIssue> {
    let mut declared: BTreeMap<String, BTreeSet<String>> = BTreeMap::new(); // ns -> mod ids ("" for core)
    let mut needs: BTreeMap<String, (String, BTreeSet<String>)> = BTreeMap::new(); // ns -> (written, mod ids)
    for ini in core {
        if let Some(ns) = declared_namespace(&read(ini)) {
            declared.entry(ns).or_default().insert(String::new());
        }
    }
    for (id, dir) in mods {
        let mut own = BTreeSet::new();
        let mut refs = BTreeMap::new();
        for ini in inis_under(dir) {
            let text = read(&ini);
            if let Some(ns) = declared_namespace(&text) {
                declared.entry(ns.clone()).or_default().insert(id.clone());
                own.insert(ns);
            }
            refs.extend(referenced_namespaces(&text));
        }
        for (ns, written) in refs {
            if !own.contains(&ns) {
                needs.entry(ns).or_insert_with(|| (written, BTreeSet::new())).1.insert(id.clone());
            }
        }
    }
    let mut out = vec![];
    for (ns, (written, ids)) in needs {
        if !declared.contains_key(&ns) {
            let (name, gamebanana_id) = friendly(&ns, &written);
            out.push(LibIssue { kind: "missing".into(), namespace: written, name, gamebanana_id, mods: ids.into_iter().collect() });
        }
    }
    for (ns, ids) in declared {
        // A library loaded by two mods (or by a mod and ZZMI itself).
        if ids.len() > 1 && KNOWN.iter().any(|(k, _, _)| ns.rsplit('\\').next() == Some(*k)) {
            let (name, gamebanana_id) = friendly(&ns, &ns);
            out.push(LibIssue { kind: "duplicate".into(), namespace: ns, name, gamebanana_id, mods: ids.into_iter().filter(|i| !i.is_empty()).collect() });
        }
    }
    out
}

/// .ini files in the ZZMI folder outside Mods (ZZMI's own Core includes).
/// Core is read to any depth: ZZMI keeps its libraries several folders down,
/// e.g. `namespace = ZZMI` in Core\ZZMI\Libraries\SlotFix\Resources.
pub fn core_inis(zzmi_root: &Path) -> Vec<PathBuf> {
    WalkDir::new(zzmi_root)
        .into_iter()
        .filter_entry(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            let in_core = e
                .path()
                .strip_prefix(zzmi_root)
                .ok()
                .and_then(|p| p.components().next())
                .is_some_and(|c| c.as_os_str().eq_ignore_ascii_case("core"));
            e.depth() == 0
                || !(n == "mods" || n.starts_with("disabled") || n == "shadercache" || n == "shaderfixes")
                    && (in_core || e.depth() <= 4)
        })
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && archive::is_mod_ini(&e.file_name().to_string_lossy()) && e.file_name() != "d3dx_user.ini")
        .map(|e| e.into_path())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn finds_missing_and_duplicate_libraries() {
        let files: HashMap<&str, &str> = HashMap::from([
            ("/m/ellen/ellen.ini", "[TextureOverrideX]\nrun = CommandList\\RabbitFX\\Run ; glow\nrun = CommandListLocal\n[KeyA]\nkey = 1\n"),
            ("/m/ellen/own.ini", "namespace = EllenStuff\n[CommandListX]\nrun = CommandList\\EllenStuff\\Y\n"),
            ("/m/lib1/rabbitfx.ini", "namespace = RabbitFX\n[CommandListRun]\n"),
            ("/m/lib2/rabbitfx.ini", "namespace = RabbitFX\n[CommandListRun]\n"),
            ("/m/miyabi/m.ini", "[TextureOverrideY]\nps-t5 = Resource\\global\\ORFix\\Tex\nrun = CommandList\\Mods\\x.ini\\Foo\n"),
        ]);
        let read = |p: &Path| files.get(p.to_str().unwrap()).unwrap_or(&"").to_string();
        // inis_under walks the disk, so test the parsing pieces directly plus check() with no folders.
        assert_eq!(declared_namespace(files["/m/lib1/rabbitfx.ini"]), Some("rabbitfx".into()));
        let r = referenced_namespaces(files["/m/ellen/ellen.ini"]);
        assert_eq!(r.keys().cloned().collect::<Vec<_>>(), vec!["rabbitfx".to_string()]);
        let r = referenced_namespaces(files["/m/miyabi/m.ini"]);
        assert_eq!(r.keys().cloned().collect::<Vec<_>>(), vec!["global\\orfix".to_string()]);
        assert_eq!(friendly("global\\orfix", "global\\ORFix").0, "ORFix");
        assert!(check(&[], &[], read).is_empty());
    }

    #[test]
    fn check_on_disk() {
        let root = std::env::temp_dir().join(format!("zmm-libs-{}", uuid::Uuid::new_v4()));
        let w = |p: &str, s: &str| {
            let f = root.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, s).unwrap();
        };
        w("Mods/Ellen/e.ini", "[TextureOverrideX]\nrun = CommandList\\RabbitFX\\Run\n");
        w("Mods/Miyabi/m.ini", "[TextureOverrideY]\nrun = CommandList\\global\\ORFix\\ORFix\n");
        w("Core/ORFix.ini", "namespace = global\\ORFix\n");
        w("Mods/A/rabbitfx.ini", "namespace = RabbitFX\n");
        w("Mods/B/RabbitFX/rabbitfx.ini", "namespace = RabbitFX\n");
        let mods: Vec<(String, PathBuf)> = ["Ellen", "Miyabi"].iter().map(|n| (n.to_string(), root.join("Mods").join(n))).collect();
        let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_default();
        let issues = check(&core_inis(&root), &mods, read);
        assert_eq!(issues.len(), 1);
        assert_eq!((issues[0].kind.as_str(), issues[0].name.as_str(), issues[0].gamebanana_id), ("missing", "RabbitFX", Some(531649)));
        assert_eq!(issues[0].mods, vec!["Ellen".to_string()]);

        let mut mods = mods;
        mods.push(("A".into(), root.join("Mods/A")));
        mods.push(("B".into(), root.join("Mods/B")));
        let issues = check(&core_inis(&root), &mods, read);
        assert_eq!(issues.len(), 1);
        assert_eq!((issues[0].kind.as_str(), issues[0].mods.clone()), ("duplicate", vec!["A".to_string(), "B".to_string()]));
        std::fs::remove_dir_all(root).ok();
    }

    /// Same folder layout as the ZZMI package (Dec 2026).
    #[test]
    fn finds_libraries_built_into_zzmi() {
        let root = std::env::temp_dir().join(format!("zmm-libs-{}", uuid::Uuid::new_v4()));
        let w = |p: &str, s: &str| {
            let f = root.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, s).unwrap();
        };
        w("Core/ZZMI/main.ini", "namespace = ZZMIv1\n");
        w("Core/ZZMI/Libraries/SlotFix/SlotFix.ini", "namespace = SlotFix\n");
        w("Core/ZZMI/Libraries/SlotFix/Resources/Resources.ini", "namespace = ZZMI\n");
        w("Mods/Ellen/e.ini", "[TextureOverrideX]\nResource\\ZZMI\\Diffuse = ref ResourceA\nrun = CommandList\\ZZMI\\SetTextures\nrun = CommandList\\RabbitFX\\Run\n");
        w("Mods/SlotFix/SlotFix.ini", "namespace = SlotFix\n");
        let m = |n: &str| (n.to_string(), root.join("Mods").join(n));
        let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_default();

        // ZZMI is there; RabbitFX really is missing.
        let issues = check(&core_inis(&root), &[m("Ellen")], read);
        assert_eq!(issues.iter().map(|i| (i.kind.as_str(), i.name.as_str())).collect::<Vec<_>>(), vec![("missing", "RabbitFX")]);

        // A separate copy of a library ZZMI already has: only the mod is listed.
        let issues = check(&core_inis(&root), &[m("SlotFix")], read);
        assert_eq!(issues.len(), 1);
        assert_eq!((issues[0].kind.as_str(), issues[0].mods.clone()), ("duplicate", vec!["SlotFix".to_string()]));
        std::fs::remove_dir_all(root).ok();
    }
}
