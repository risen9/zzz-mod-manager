//! The mod library: what's in ZZMI\Mods, what's enabled, profiles, and the
//! folder renames that make it real on disk.
//!
//! Model: every top-level folder in `Mods` is one mod. ZZMI's d3dx.ini has
//! `exclude_recursive = DISABLED*`, so a mod is disabled by renaming its
//! folder to `DISABLED_<name>` (the same convention XXMI and other managers
//! use). The disk is the source of truth: folders the user already had, or
//! adds by hand, are picked up automatically; `library.json` only adds what
//! the disk can't say (GameBanana source, thumbnail, profiles).
//!
//! ShaderFixes mods (shader replacements such as censor removers) keep their
//! files in a `ShaderFixes` folder inside the mod folder like any other mod.
//! 3DMigoto only loads those from ZZMI\ShaderFixes, so while such a mod is
//! enabled its files are copied there, and removed again when it's disabled
//! or uninstalled. `Library::shader_owned` records which files the app put
//! there, so files the user added by hand are never touched.

use crate::archive::{self, ModOption, ScanResult};
use crate::zzmi::ZzmiPaths;
use anyhow::{Context, Result, anyhow, bail};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use walkdir::WalkDir;

pub const DISABLED_PREFIX: &str = "DISABLED_";

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct ModSource {
    /// Always "gamebanana" for now.
    #[serde(default = "default_provider")]
    pub provider: String,
    pub mod_id: i64,
    pub file_id: i64,
    pub file_name: String,
    pub file_version: String,
}

fn default_provider() -> String {
    "gamebanana".into()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct InstalledMod {
    pub id: String,
    /// Folder name in Mods without any DISABLED prefix.
    pub folder: String,
    /// Folder name on disk right now (with the prefix when disabled).
    #[serde(default)]
    pub disk_name: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub summary: String,
    pub thumbnail_url: Option<String>,
    /// Store category, e.g. "Ellen Joe" (agent subcategory) or "UI".
    pub category: String,
    pub source: Option<ModSource>,
    pub enabled: bool,
    pub size: u64,
    pub installed_at: DateTime<Utc>,
    /// True when the folder was already in Mods (not installed by this app).
    #[serde(default)]
    pub adopted: bool,
    /// Loadable .ini files in the mod folder's top level.
    #[serde(default)]
    pub inis: Vec<String>,
    /// A preview image the author shipped in the folder (absolute path).
    #[serde(default)]
    pub preview: Option<String>,
    /// Files it puts in ZZMI\ShaderFixes while enabled (0 for most mods).
    #[serde(default)]
    pub shader_fixes: usize,
    /// One-skin-per-agent mode leaves this mod on next to the agent's other
    /// mods (e.g. a physics or body mod rather than an outfit).
    #[serde(default)]
    pub allow_both: bool,
    /// Its d3dx_user.ini lines from when it was last turned off, put back
    /// when it's turned on so variant choices survive.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saved_vars: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub enabled: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub mods: Vec<InstalledMod>,
    pub profiles: Vec<Profile>,
    pub active_profile: String,
    /// True after "Launch Vanilla" disabled every mod; "Launch Modded" restores.
    #[serde(default)]
    pub vanilla_mode: bool,
    /// File names in ZZMI\ShaderFixes that this app copied there -> mod id.
    #[serde(default)]
    pub shader_owned: BTreeMap<String, String>,
    /// Game version last seen, and the last game patch the app noticed.
    #[serde(default)]
    pub game_version: String,
    #[serde(default)]
    pub patch: Option<GamePatch>,
}

/// A game update the app noticed. Mods installed before it may be broken
/// until they're updated, fixed, or the user says they're fine.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GamePatch {
    pub from: String,
    pub to: String,
    pub at: DateTime<Utc>,
    /// Mods the user checked and marked as working.
    #[serde(default)]
    pub ok: Vec<String>,
    #[serde(default)]
    pub dismissed: bool,
}

impl Default for Library {
    fn default() -> Self {
        Self {
            mods: vec![],
            profiles: vec![Profile { id: "default".into(), name: "Default".into(), enabled: vec![] }],
            active_profile: "default".into(),
            vanilla_mode: false,
            shader_owned: BTreeMap::new(),
            game_version: String::new(),
            patch: None,
        }
    }
}

/// Metadata supplied by the caller when finishing an install.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct InstallMeta {
    pub name: String,
    pub author: String,
    pub version: String,
    pub summary: String,
    pub thumbnail_url: Option<String>,
    pub category: String,
    pub source: Option<ModSource>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Staged {
    pub staging_id: String,
    pub scan: ScanResult,
}

/// Two enabled mods that replace the same in-game textures/meshes.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    pub mods: Vec<String>,
    pub names: Vec<String>,
    pub shared: usize,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct KeyBind {
    pub file: String,
    pub section: String,
    pub key: String,
    pub back: String,
    /// cycle | toggle | hold | activate (3DMigoto's `type`).
    pub kind: String,
    /// Comment lines the author wrote above the section.
    pub comment: String,
    /// Variables the key changes, e.g. "$swapvar = 0,1,2".
    pub vars: Vec<String>,
}

/// One enabled mod's hotkeys, for the in-game overlay.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModKeys {
    pub id: String,
    pub name: String,
    pub category: String,
    pub keys: Vec<KeyBind>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NoteFile {
    pub file: String,
    pub text: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModHelp {
    pub keys: Vec<KeyBind>,
    pub notes: Vec<NoteFile>,
}

pub struct Store {
    path: PathBuf,
    pub lib: Library,
    /// Texture hashes per mod folder, keyed by the newest .ini mtime.
    hash_cache: HashMap<PathBuf, (SystemTime, HashSet<String>)>,
}

/// Split "DISABLED_Foo" / "DISABLED Foo" / "disabled-Foo" into ("Foo", false).
pub fn strip_disabled(name: &str) -> (String, bool) {
    if name.len() > 8 && name[..8].eq_ignore_ascii_case("disabled") {
        let rest = name[8..].trim_start_matches(['_', ' ', '-']);
        if !rest.is_empty() {
            return (rest.to_string(), false);
        }
    }
    (name.to_string(), true)
}

/// Make a mod name safe as a Windows folder name.
pub fn folder_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { ' ' } else { c })
        .collect();
    let mut s = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    s = s.trim_matches(['.', ' ']).to_string();
    if s.chars().count() > 80 {
        s = s.chars().take(80).collect::<String>().trim_end().to_string();
    }
    let (base, _) = strip_disabled(&s);
    let reserved = ["con", "prn", "aux", "nul", "com1", "lpt1"];
    if base.is_empty() || reserved.contains(&base.to_lowercase().as_str()) { "Mod".into() } else { base }
}

fn top_level_info(dir: &Path) -> (Vec<String>, Option<String>) {
    let mut inis = vec![];
    let mut preview = None;
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.filter_map(|e| e.ok()) {
            if !e.file_type().map(|t| t.is_file()).unwrap_or(false) {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            let lower = name.to_lowercase();
            if archive::is_mod_ini(&name) {
                inis.push(name);
            } else if preview.is_none()
                && ["preview", "cover", "thumbnail", "thumb"].iter().any(|p| lower.starts_with(p))
                && [".png", ".jpg", ".jpeg", ".webp", ".gif"].iter().any(|x| lower.ends_with(x))
            {
                preview = Some(e.path().to_string_lossy().to_string());
            }
        }
    }
    inis.sort();
    (inis, preview)
}

fn dir_size(p: &Path) -> u64 {
    WalkDir::new(p).into_iter().filter_map(|e| e.ok()).filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()
}

/// Prettify a folder name for display: "[LL] Evelyn_Ultimate-v2" -> "[LL] Evelyn Ultimate-v2".
fn display_name(folder: &str) -> String {
    let s = folder.replace('_', " ");
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() { folder.to_string() } else { s }
}

impl Store {
    pub fn load(path: PathBuf) -> Self {
        let lib = fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Self { path, lib, hash_cache: HashMap::new() }
    }

    pub fn save(&self) -> Result<()> {
        if let Some(p) = self.path.parent() {
            fs::create_dir_all(p)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&self.lib)?)?;
        fs::rename(tmp, &self.path)?;
        Ok(())
    }

    fn find(&self, id: &str) -> Result<usize> {
        self.lib.mods.iter().position(|m| m.id == id).ok_or_else(|| anyhow!("mod not found"))
    }

    pub fn dir_of(&self, z: &ZzmiPaths, m: &InstalledMod) -> PathBuf {
        z.mods().join(if m.disk_name.is_empty() { &m.folder } else { &m.disk_name })
    }

    /// Bring the library in line with the Mods folder: adopt folders the app
    /// hasn't seen, forget ones that are gone, and read each one's state.
    pub fn reconcile(&mut self, z: &ZzmiPaths) -> Result<()> {
        fs::create_dir_all(z.mods()).ok();
        let mut on_disk: Vec<(String, String, bool)> = vec![]; // (base, disk name, enabled)
        for e in fs::read_dir(z.mods())?.filter_map(|e| e.ok()) {
            if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let disk = e.file_name().to_string_lossy().to_string();
            if disk.starts_with('.') {
                continue;
            }
            let (base, enabled) = strip_disabled(&disk);
            // "X" and "DISABLED_X" side by side: keep both, the second under its full name.
            let base = if on_disk.iter().any(|(b, _, _)| b.eq_ignore_ascii_case(&base)) { disk.clone() } else { base };
            on_disk.push((base, disk, enabled));
        }
        on_disk.sort_by_key(|a| a.0.to_lowercase());

        let before = serde_json::to_string(&self.lib).unwrap_or_default();
        let mut kept: Vec<InstalledMod> = vec![];
        for (base, disk, enabled) in on_disk {
            let dir = z.mods().join(&disk);
            let (inis, preview) = top_level_info(&dir);
            let existing = self.lib.mods.iter().position(|m| m.folder.eq_ignore_ascii_case(&base));
            let mut m = match existing {
                Some(i) => self.lib.mods.remove(i),
                None => InstalledMod {
                    id: uuid::Uuid::new_v4().to_string(),
                    folder: base.clone(),
                    disk_name: disk.clone(),
                    name: display_name(&base),
                    author: String::new(),
                    version: String::new(),
                    summary: String::new(),
                    thumbnail_url: None,
                    category: String::new(),
                    source: None,
                    enabled,
                    size: dir_size(&dir),
                    installed_at: fs::metadata(&dir).and_then(|m| m.modified()).map(DateTime::<Utc>::from).unwrap_or_else(|_| Utc::now()),
                    adopted: true,
                    inis: vec![],
                    preview: None,
                    shader_fixes: 0,
                    allow_both: false,
                    saved_vars: vec![],
                },
            };
            m.folder = base;
            m.disk_name = disk;
            m.enabled = enabled;
            m.inis = inis;
            m.preview = preview;
            m.shader_fixes = shader_sources(&dir).len();
            kept.push(m);
        }
        self.lib.mods = kept;
        let _ = self.sync_shader_fixes(z);
        // 3DMigoto drops the lines of mods it hasn't loaded yet whenever it
        // saves (e.g. a mod turned on but the game not reloaded). Put the
        // saved ones of every enabled mod back.
        let saved: Vec<String> = self.lib.mods.iter().filter(|m| m.enabled).flat_map(|m| m.saved_vars.iter().cloned()).collect();
        if let Err(e) = crate::persist::put_back(&z.d3dx_user_ini(), &saved) {
            log::warn!("couldn't restore saved variants: {e}");
        }

        // The active profile mirrors the disk, so toggling a folder by hand
        // (or in another tool) doesn't get undone by switching profiles later.
        let ids: HashSet<String> = self.lib.mods.iter().map(|m| m.id.clone()).collect();
        for p in &mut self.lib.profiles {
            p.enabled.retain(|x| ids.contains(x));
        }
        if !self.lib.vanilla_mode {
            let enabled: Vec<String> = self.lib.mods.iter().filter(|m| m.enabled).map(|m| m.id.clone()).collect();
            let active = self.lib.active_profile.clone();
            if let Some(p) = self.lib.profiles.iter_mut().find(|p| p.id == active) {
                p.enabled = enabled;
            }
        }
        if serde_json::to_string(&self.lib).unwrap_or_default() != before {
            self.save()?;
        }
        Ok(())
    }

    // ---------- install ----------

    /// A folder name in Mods that's free whether the mod ends up enabled or not.
    fn free_folder(&self, z: &ZzmiPaths, want: &str) -> String {
        let taken = |f: &str| {
            z.mods().join(f).exists()
                || z.mods().join(format!("{DISABLED_PREFIX}{f}")).exists()
                || self.lib.mods.iter().any(|m| m.folder.eq_ignore_ascii_case(f))
        };
        if !taken(want) {
            return want.to_string();
        }
        (2..).map(|n| format!("{want} ({n})")).find(|f| !taken(f)).unwrap()
    }

    pub fn discard_staging(staging_root: &Path, staging_id: &str) {
        if is_simple_id(staging_id) {
            fs::remove_dir_all(staging_root.join(staging_id)).ok();
        }
    }

    pub fn finalize(&mut self, z: &ZzmiPaths, staging_root: &Path, staging_id: &str, choices: &[usize], meta: InstallMeta, enable: bool) -> Result<InstalledMod> {
        if !is_simple_id(staging_id) {
            bail!("bad staging id");
        }
        let dir = staging_root.join(staging_id);
        let scan = archive::scan(&dir)?;
        let chosen: Vec<&ModOption> = choices.iter().filter_map(|i| scan.options.get(*i)).collect();
        if chosen.is_empty() {
            bail!("Pick at least one option to install.");
        }
        self.reconcile(z)?;

        // Reinstalling or updating the same GameBanana file replaces the old copy.
        if let Some(src) = &meta.source {
            let replaced: Vec<String> = self
                .lib
                .mods
                .iter()
                .filter(|m| m.source.as_ref().is_some_and(|s| s.provider == src.provider && s.mod_id == src.mod_id && s.file_id == src.file_id))
                .map(|m| m.id.clone())
                .collect();
            for old in replaced {
                self.uninstall(z, &old)?;
            }
        }

        let last = |label: &str| label.rsplit('/').next().unwrap_or(label).to_string();
        let want = if !meta.name.trim().is_empty() {
            folder_name(&meta.name)
        } else if chosen.len() == 1 && !chosen[0].label.is_empty() {
            folder_name(&last(&chosen[0].label))
        } else {
            "Mod".into()
        };
        let folder = self.free_folder(z, &want);
        let disk_name = if enable { folder.clone() } else { format!("{DISABLED_PREFIX}{folder}") };
        let target = z.mods().join(&disk_name);

        if chosen.len() == 1 {
            let src = if chosen[0].label.is_empty() { dir.clone() } else { dir.join(&chosen[0].label) };
            move_dir(&src, &target)?;
        } else {
            fs::create_dir_all(&target)?;
            let mut used: HashSet<String> = HashSet::new();
            for opt in &chosen {
                let mut sub = folder_name(&last(&opt.label));
                while !used.insert(sub.to_lowercase()) {
                    sub.push('_');
                }
                move_dir(&dir.join(&opt.label), &target.join(sub))?;
            }
        }
        fs::remove_dir_all(&dir).ok();

        let (inis, preview) = top_level_info(&target);
        let m = InstalledMod {
            id: uuid::Uuid::new_v4().to_string(),
            folder,
            disk_name,
            name: if meta.name.trim().is_empty() { display_name(&want) } else { meta.name.trim().to_string() },
            author: meta.author,
            version: meta.version,
            summary: meta.summary,
            thumbnail_url: meta.thumbnail_url,
            category: meta.category,
            source: meta.source,
            enabled: enable,
            size: chosen.iter().map(|o| o.size).sum(),
            installed_at: Utc::now(),
            adopted: false,
            inis,
            preview,
            shader_fixes: shader_sources(&target).len(),
            allow_both: false,
            saved_vars: vec![],
        };
        if enable && !self.lib.vanilla_mode {
            let active = self.lib.active_profile.clone();
            if let Some(p) = self.lib.profiles.iter_mut().find(|p| p.id == active) {
                p.enabled.push(m.id.clone());
            }
        }
        self.lib.mods.push(m.clone());
        let clashes = self.sync_shader_fixes(z);
        self.save()?;
        shader_clash_error(&m, &clashes)?;
        Ok(m)
    }

    // ---------- enable / disable ----------

    fn place(&mut self, z: &ZzmiPaths, idx: usize, enable: bool) -> Result<()> {
        let m = &self.lib.mods[idx];
        if m.enabled == enable {
            return Ok(());
        }
        let from = self.dir_of(z, m);
        let saved = if enable { vec![] } else { crate::persist::snapshot(&z.d3dx_user_ini(), &from, &m.folder) };
        let new_name = if enable { m.folder.clone() } else { format!("{DISABLED_PREFIX}{}", m.folder) };
        let to = z.mods().join(&new_name);
        if to.exists() {
            bail!("Can't {} {}: a folder named \"{new_name}\" is already in Mods.", if enable { "enable" } else { "disable" }, m.name);
        }
        fs::rename(&from, &to).with_context(|| {
            format!("Couldn't rename the folder of {}. Close anything that has it open (Explorer, an image viewer) and try again", m.name)
        })?;
        let m = &mut self.lib.mods[idx];
        m.disk_name = new_name;
        m.enabled = enable;
        if !saved.is_empty() {
            m.saved_vars = saved;
        }
        if enable && let Err(e) = crate::persist::put_back(&z.d3dx_user_ini(), &m.saved_vars) {
            log::warn!("couldn't restore saved variants of {}: {e}", m.name);
        }
        if let Some(p) = &m.preview {
            m.preview = Some(to.join(Path::new(p).file_name().unwrap_or_default()).to_string_lossy().to_string());
        }
        Ok(())
    }

    pub fn set_enabled(&mut self, z: &ZzmiPaths, id: &str, enable: bool) -> Result<()> {
        let idx = self.find(id)?;
        self.place(z, idx, enable)?;
        self.lib.vanilla_mode = false;
        let active = self.lib.active_profile.clone();
        if let Some(p) = self.lib.profiles.iter_mut().find(|p| p.id == active) {
            p.enabled.retain(|x| x != id);
            if enable {
                p.enabled.push(id.to_string());
            }
        }
        let clashes = self.sync_shader_fixes(z);
        self.save()?;
        shader_clash_error(&self.lib.mods[idx], &clashes)
    }

    /// Send a mod's folder to the Recycle Bin.
    pub fn uninstall(&mut self, z: &ZzmiPaths, id: &str) -> Result<()> {
        let idx = self.find(id)?;
        let dir = self.dir_of(z, &self.lib.mods[idx]);
        if dir.exists() {
            remove_dir(&dir).with_context(|| format!("Couldn't delete {}", dir.display()))?;
        }
        self.lib.mods.remove(idx);
        for p in &mut self.lib.profiles {
            p.enabled.retain(|x| x != id);
        }
        self.sync_shader_fixes(z);
        self.save()
    }

    /// Record the game version; a change from the last one starts a patch.
    pub fn note_game_version(&mut self, version: &str) -> Result<()> {
        if version.is_empty() || self.lib.game_version == version {
            return Ok(());
        }
        if !self.lib.game_version.is_empty() {
            self.lib.patch = Some(GamePatch { from: self.lib.game_version.clone(), to: version.to_string(), at: Utc::now(), ok: vec![], dismissed: false });
        }
        self.lib.game_version = version.to_string();
        self.save()
    }

    /// Mods installed before the last game patch that nobody marked as fine.
    pub fn maybe_broken(&self) -> Vec<String> {
        let Some(p) = &self.lib.patch else { return vec![] };
        if p.dismissed {
            return vec![];
        }
        self.lib.mods.iter().filter(|m| m.installed_at < p.at && !p.ok.contains(&m.id)).map(|m| m.id.clone()).collect()
    }

    /// Mark mods as working after the patch (all of them when `ids` is empty).
    pub fn patch_ok(&mut self, ids: &[String]) -> Result<()> {
        let Some(p) = self.lib.patch.as_mut() else { return Ok(()) };
        if ids.is_empty() {
            p.dismissed = true;
        } else {
            p.ok.extend(ids.iter().cloned());
        }
        self.save()
    }

    pub fn set_allow_both(&mut self, id: &str, allow: bool) -> Result<()> {
        let idx = self.find(id)?;
        self.lib.mods[idx].allow_both = allow;
        self.save()
    }

    pub fn rename(&mut self, id: &str, name: &str) -> Result<()> {
        let idx = self.find(id)?;
        if name.trim().is_empty() {
            bail!("The name can't be empty.");
        }
        self.lib.mods[idx].name = name.trim().to_string();
        self.save()
    }

    // ---------- profiles ----------

    fn apply_set(&mut self, z: &ZzmiPaths, want: &HashSet<String>) -> Result<()> {
        let mut errors = vec![];
        for i in 0..self.lib.mods.len() {
            let on = want.contains(&self.lib.mods[i].id);
            if let Err(e) = self.place(z, i, on) {
                errors.push(e.to_string());
            }
        }
        for (id, file) in self.sync_shader_fixes(z) {
            if let Some(m) = self.lib.mods.iter().find(|m| m.id == id) {
                errors.push(clash_text(&m.name, &[file]));
            }
        }
        if !errors.is_empty() {
            self.save().ok();
            bail!("{}", errors.join("\n"));
        }
        Ok(())
    }

    pub fn apply_profile(&mut self, z: &ZzmiPaths, profile_id: &str) -> Result<()> {
        let p = self.lib.profiles.iter().find(|p| p.id == profile_id).ok_or_else(|| anyhow!("profile not found"))?;
        let want: HashSet<String> = p.enabled.iter().cloned().collect();
        self.lib.active_profile = profile_id.to_string();
        self.lib.vanilla_mode = false;
        self.apply_set(z, &want)?;
        self.save()
    }

    pub fn create_profile(&mut self, name: &str, copy_current: bool) -> Result<Profile> {
        let enabled = if copy_current { self.lib.mods.iter().filter(|m| m.enabled).map(|m| m.id.clone()).collect() } else { vec![] };
        let p = Profile { id: uuid::Uuid::new_v4().to_string(), name: name.trim().to_string(), enabled };
        self.lib.profiles.push(p.clone());
        self.save()?;
        Ok(p)
    }

    pub fn rename_profile(&mut self, id: &str, name: &str) -> Result<()> {
        let p = self.lib.profiles.iter_mut().find(|p| p.id == id).ok_or_else(|| anyhow!("profile not found"))?;
        p.name = name.trim().to_string();
        self.save()
    }

    pub fn delete_profile(&mut self, id: &str) -> Result<()> {
        if self.lib.profiles.len() <= 1 {
            bail!("You need at least one profile.");
        }
        if self.lib.active_profile == id {
            bail!("Switch to another profile before deleting this one.");
        }
        self.lib.profiles.retain(|p| p.id != id);
        self.save()
    }

    /// Disable every mod for a clean launch without touching the profile.
    pub fn vanilla(&mut self, z: &ZzmiPaths) -> Result<()> {
        self.lib.vanilla_mode = true;
        self.apply_set(z, &HashSet::new())?;
        self.save()
    }

    pub fn modded(&mut self, z: &ZzmiPaths) -> Result<()> {
        if !self.lib.vanilla_mode {
            return Ok(());
        }
        let active = self.lib.active_profile.clone();
        self.apply_profile(z, &active)
    }

    // ---------- ShaderFixes ----------

    /// Make ZZMI\ShaderFixes match the enabled mods: copy in the files of
    /// enabled ShaderFixes mods, remove the ones this app put there for mods
    /// that are now off or gone. Returns (mod id, file) for files it couldn't
    /// place because a different file with that name is already there.
    pub fn sync_shader_fixes(&mut self, z: &ZzmiPaths) -> Vec<(String, String)> {
        let mut want: BTreeMap<String, (String, PathBuf)> = BTreeMap::new(); // file -> (mod id, source)
        for m in self.lib.mods.iter().filter(|m| m.enabled && m.shader_fixes > 0) {
            for src in shader_sources(&self.dir_of(z, m)) {
                let name = src.file_name().unwrap_or_default().to_string_lossy().to_string();
                want.entry(name).or_insert((m.id.clone(), src));
            }
        }
        if want.is_empty() && self.lib.shader_owned.is_empty() {
            return vec![];
        }
        let dest_dir = z.shader_fixes();
        let before = self.lib.shader_owned.clone();
        // Files we placed that are no longer wanted (or now belong to another mod).
        let stale: Vec<String> = self.lib.shader_owned.iter().filter(|(f, id)| want.get(*f).is_none_or(|(w, _)| w != *id)).map(|(f, _)| f.clone()).collect();
        for f in stale {
            let p = dest_dir.join(&f);
            if !p.exists() || fs::remove_file(&p).is_ok() {
                self.lib.shader_owned.remove(&f);
            }
        }
        let mut clashes = vec![];
        if !want.is_empty() {
            fs::create_dir_all(&dest_dir).ok();
        }
        for (f, (id, src)) in want {
            let dest = dest_dir.join(&f);
            let ours = self.lib.shader_owned.get(&f) == Some(&id);
            if dest.exists() && !ours {
                // Already there from a manual install: adopt it if identical.
                if same_file(&src, &dest) {
                    self.lib.shader_owned.insert(f, id);
                } else {
                    clashes.push((id, f));
                }
                continue;
            }
            if (!dest.exists() || !same_file(&src, &dest)) && fs::copy(&src, &dest).is_err() {
                continue;
            }
            self.lib.shader_owned.insert(f, id);
        }
        if self.lib.shader_owned != before {
            self.save().ok();
        }
        clashes
    }

    // ---------- inspection ----------

    fn hashes(&mut self, dir: &Path) -> HashSet<String> {
        let inis: Vec<PathBuf> = loadable_inis(dir);
        let newest = inis.iter().filter_map(|p| fs::metadata(p).and_then(|m| m.modified()).ok()).max().unwrap_or(SystemTime::UNIX_EPOCH);
        if let Some((t, h)) = self.hash_cache.get(dir)
            && *t == newest {
                return h.clone();
            }
        let mut out = HashSet::new();
        for ini in inis {
            out.extend(texture_hashes(&read_text(&ini)));
        }
        self.hash_cache.insert(dir.to_path_buf(), (newest, out.clone()));
        out
    }

    /// Enabled mods that replace the same game assets (same texture/mesh hash).
    /// Only one of them shows in game, or they glitch each other.
    pub fn conflicts(&mut self, z: &ZzmiPaths) -> Vec<Conflict> {
        let enabled: Vec<(String, String, PathBuf)> =
            self.lib.mods.iter().filter(|m| m.enabled).map(|m| (m.id.clone(), m.name.clone(), self.dir_of(z, m))).collect();
        let sets: Vec<HashSet<String>> = enabled.iter().map(|(_, _, d)| self.hashes(d)).collect();
        let mut out = vec![];
        for i in 0..enabled.len() {
            for j in i + 1..enabled.len() {
                let shared = sets[i].intersection(&sets[j]).count();
                if shared > 0 {
                    out.push(Conflict { mods: vec![enabled[i].0.clone(), enabled[j].0.clone()], names: vec![enabled[i].1.clone(), enabled[j].1.clone()], shared });
                }
            }
        }
        out
    }

    /// Enabled mods that would clash with `id` if it were turned on.
    pub fn clashes_with(&mut self, z: &ZzmiPaths, id: &str) -> Result<Vec<String>> {
        let idx = self.find(id)?;
        let mine = self.hashes(&self.dir_of(z, &self.lib.mods[idx]));
        if mine.is_empty() {
            return Ok(vec![]);
        }
        let others: Vec<(String, PathBuf)> =
            self.lib.mods.iter().filter(|m| m.enabled && m.id != id).map(|m| (m.id.clone(), self.dir_of(z, m))).collect();
        Ok(others.into_iter().filter(|(_, d)| !self.hashes(d).is_disjoint(&mine)).map(|(i, _)| i).collect())
    }

    /// Hotkeys from the mod's .ini files and the readme/help text it ships.
    pub fn help(&self, z: &ZzmiPaths, id: &str) -> Result<ModHelp> {
        let dir = self.dir_of(z, &self.lib.mods[self.find(id)?]);
        let mut keys = vec![];
        for ini in loadable_inis(&dir) {
            let rel = ini.strip_prefix(&dir).unwrap_or(&ini).to_string_lossy().replace('\\', "/");
            keys.extend(parse_keys(&read_text(&ini), &rel));
        }
        let mut notes = vec![];
        for e in WalkDir::new(&dir).max_depth(2).into_iter().filter_entry(|e| e.depth() == 0 || !is_disabled_name(e)).filter_map(|e| e.ok()) {
            let lower = e.file_name().to_string_lossy().to_lowercase();
            if e.file_type().is_file() && (lower.ends_with(".txt") || lower.ends_with(".md")) && e.metadata().map(|m| m.len() < 256 * 1024).unwrap_or(false) {
                let text = read_text(e.path());
                if !text.trim().is_empty() {
                    let file = e.path().strip_prefix(&dir).unwrap_or(e.path()).to_string_lossy().replace('\\', "/");
                    notes.push(NoteFile { file, text: text.chars().take(20_000).collect() });
                }
            }
        }
        notes.sort_by_key(|n| (!n.file.to_lowercase().contains("read"), n.file.clone()));
        Ok(ModHelp { keys, notes })
    }
}

impl Store {
    /// Hotkeys of every enabled mod that has any, sorted by name.
    pub fn overlay_keys(&self, z: &ZzmiPaths) -> Vec<ModKeys> {
        let mut out: Vec<ModKeys> = self
            .lib
            .mods
            .iter()
            .filter(|m| m.enabled)
            .filter_map(|m| {
                let dir = self.dir_of(z, m);
                let mut keys = vec![];
                for ini in loadable_inis(&dir) {
                    let rel = ini.strip_prefix(&dir).unwrap_or(&ini).to_string_lossy().replace('\\', "/");
                    keys.extend(parse_keys(&read_text(&ini), &rel));
                }
                (!keys.is_empty()).then(|| ModKeys { id: m.id.clone(), name: m.name.clone(), category: m.category.clone(), keys })
            })
            .collect();
        out.sort_by_key(|m| m.name.to_lowercase());
        out
    }
}

/// Files in `ShaderFixes` folders inside a mod folder (skipping DISABLED* folders).
fn shader_sources(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = WalkDir::new(dir)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !is_disabled_name(e))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && e.path().parent().and_then(|p| p.file_name()).is_some_and(|n| archive::is_shader_fixes_dir(&n.to_string_lossy())))
        .map(|e| e.into_path())
        .collect();
    out.sort();
    out
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::metadata(a), fs::metadata(b)) {
        (Ok(x), Ok(y)) if x.len() == y.len() => fs::read(a).ok() == fs::read(b).ok(),
        _ => false,
    }
}

fn clash_text(name: &str, files: &[String]) -> String {
    format!(
        "{name}: ZZMI\\ShaderFixes already has a different {} ({}), probably from another mod or a manual install. Remove it there, then turn {name} off and on again.",
        if files.len() == 1 { "file with the same name" } else { "set of files with the same names" },
        files.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
    )
}

fn shader_clash_error(m: &InstalledMod, clashes: &[(String, String)]) -> Result<()> {
    let files: Vec<String> = clashes.iter().filter(|(id, _)| *id == m.id).map(|(_, f)| f.clone()).collect();
    if files.is_empty() { Ok(()) } else { bail!("{}", clash_text(&m.name, &files)) }
}

fn is_disabled_name(e: &walkdir::DirEntry) -> bool {
    e.file_name().to_string_lossy().to_lowercase().starts_with("disabled")
}

/// .ini files 3DMigoto loads from a mod folder (skips DISABLED* anywhere).
fn loadable_inis(dir: &Path) -> Vec<PathBuf> {
    WalkDir::new(dir)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !is_disabled_name(e))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && archive::is_mod_ini(&e.file_name().to_string_lossy()))
        .map(|e| e.into_path())
        .collect()
}

/// Read a text file that may be UTF-8 (with BOM), UTF-16 or Latin-1.
pub fn read_text(p: &Path) -> String {
    let Ok(bytes) = fs::read(p) else { return String::new() };
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let u: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&u);
    }
    let b = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    String::from_utf8_lossy(b).to_string()
}

fn section_name(line: &str) -> Option<String> {
    let t = line.trim();
    (t.starts_with('[') && t.ends_with(']')).then(|| t[1..t.len() - 1].trim().to_string())
}

/// `hash = abcd1234` lines in TextureOverride sections. Sections that set
/// match_priority are made to coexist with other mods, so they don't count.
pub fn texture_hashes(ini: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut current: Option<(String, bool)> = None; // (hash, has priority)
    let mut in_override = false;
    let mut flush = |cur: &mut Option<(String, bool)>| {
        if let Some((h, prio)) = cur.take()
            && !prio {
                out.insert(h);
            }
    };
    for line in ini.lines() {
        if let Some(sec) = section_name(line) {
            flush(&mut current);
            in_override = sec.to_lowercase().starts_with("textureoverride");
            continue;
        }
        if !in_override {
            continue;
        }
        let t = line.trim();
        if let Some((k, v)) = t.split_once('=') {
            let k = k.trim().to_lowercase();
            if k == "hash" {
                let v = v.split(';').next().unwrap_or("").trim().to_lowercase();
                if !v.is_empty() {
                    let prio = current.as_ref().is_some_and(|c| c.1);
                    current = Some((v, prio));
                }
            } else if k == "match_priority" {
                current = Some((current.map(|c| c.0).unwrap_or_default(), true));
            }
        }
    }
    flush(&mut current);
    out.remove("");
    out
}

/// A commented-out line of code (`$var = 0,1,2`, `key = VK_UP`) or a bare
/// list of values (`,3,3`), not words describing the key.
fn is_code_comment(c: &str) -> bool {
    if !c.chars().any(|ch| ch.is_alphabetic()) {
        return true;
    }
    let Some((name, _)) = c.split_once('=') else { return false };
    let name = name.trim();
    !name.is_empty() && name.chars().all(|ch| ch.is_alphanumeric() || "$\\_.".contains(ch))
}

/// Pull [Key*] sections out of an ini.
pub fn parse_keys(ini: &str, file: &str) -> Vec<KeyBind> {
    let mut out: Vec<KeyBind> = vec![];
    let mut comments: Vec<String> = vec![];
    let mut cur: Option<KeyBind> = None;
    for line in ini.lines() {
        let t = line.trim();
        if let Some(sec) = section_name(t) {
            if let Some(k) = cur.take() {
                out.push(k);
            }
            if sec.to_lowercase().starts_with("key") {
                cur = Some(KeyBind {
                    file: file.to_string(),
                    section: sec,
                    key: String::new(),
                    back: String::new(),
                    kind: String::new(),
                    comment: comments.join("\n"),
                    vars: vec![],
                });
            }
            comments.clear();
            continue;
        }
        if let Some(c) = t.strip_prefix(';') {
            let c = c.trim().trim_matches(['-', '=', '*', '#']).trim();
            if !c.is_empty() && !is_code_comment(c) {
                comments.push(c.to_string());
            }
            continue;
        }
        if t.is_empty() {
            continue;
        }
        // Comments only describe the section right below them.
        comments.clear();
        let Some(k) = cur.as_mut() else { continue };
        let Some((name, value)) = t.split_once('=') else { continue };
        let (name, value) = (name.trim(), value.split(';').next().unwrap_or("").trim());
        match name.to_lowercase().as_str() {
            "key" => k.key = if k.key.is_empty() { value.to_string() } else { format!("{} or {value}", k.key) },
            "back" => k.back = value.to_string(),
            "type" => k.kind = value.to_lowercase(),
            n if n.starts_with('$') => k.vars.push(format!("{name} = {value}")),
            _ => {}
        }
    }
    if let Some(k) = cur.take() {
        out.push(k);
    }
    out.retain(|k| !k.key.is_empty());
    out
}

/// Extract an archive into a fresh staging folder and list the mod folders in it.
pub fn stage(staging_root: &Path, archive_path: &Path) -> Result<Staged> {
    let staging_id = uuid::Uuid::new_v4().to_string();
    let dir = staging_root.join(&staging_id);
    if archive::is_archive(archive_path) {
        archive::extract_recursive(archive_path, &dir)?;
    } else if archive_path.is_dir() {
        copy_dir(archive_path, &dir.join(archive_path.file_name().unwrap_or_default()))?;
    } else {
        bail!("Pick a .zip, .7z or .rar archive, or a mod folder.");
    }
    let scan = archive::scan(&dir)?;
    if scan.options.is_empty() {
        fs::remove_dir_all(&dir).ok();
        if !scan.ignored.is_empty() {
            bail!("This has no mod .ini files, only {}. It's probably a tool; install it by hand.", scan.ignored.join(", "));
        }
        bail!("No .ini files or ShaderFixes folder found, so this doesn't look like a ZZMI mod.");
    }
    Ok(Staged { staging_id, scan })
}

/// Zip the whole Mods folder.
pub fn backup_mods(z: &ZzmiPaths, dest: &Path) -> Result<usize> {
    let out = fs::File::create(dest).with_context(|| format!("creating {}", dest.display()))?;
    let mut zip = zip::ZipWriter::new(out);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
    let mut n = 0;
    for e in WalkDir::new(z.mods()).into_iter().filter_map(|e| e.ok()).filter(|e| e.file_type().is_file()) {
        let rel = e.path().strip_prefix(z.mods())?.to_string_lossy().replace('\\', "/");
        zip.start_file(rel, opts)?;
        std::io::copy(&mut fs::File::open(e.path())?, &mut zip)?;
        n += 1;
    }
    zip.finish()?;
    Ok(n)
}

/// Put mod folders from a backup zip back into Mods. A folder that already
/// exists (enabled or disabled) is skipped as a whole, never overwritten.
pub fn restore_mods(z: &ZzmiPaths, src: &Path) -> Result<(usize, usize)> {
    let mut zip = zip::ZipArchive::new(fs::File::open(src)?)?;
    fs::create_dir_all(z.mods())?;
    let exists = |top: &str| {
        let (base, _) = strip_disabled(top);
        z.mods().join(&base).exists() || z.mods().join(format!("{DISABLED_PREFIX}{base}")).exists()
    };
    let mut tops: BTreeMap<String, bool> = BTreeMap::new(); // folder -> restore it?
    for i in 0..zip.len() {
        let entry = zip.by_index(i)?;
        let Some(rel) = entry.enclosed_name() else { continue };
        let Some(top) = rel.components().next().map(|c| c.as_os_str().to_string_lossy().to_string()) else { continue };
        if rel.components().count() < 2 {
            continue; // loose files in Mods aren't mods
        }
        let ok = !exists(&top);
        tops.entry(top).or_insert(ok);
    }
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let Some(rel) = entry.enclosed_name() else { continue };
        let Some(top) = rel.components().next().map(|c| c.as_os_str().to_string_lossy().to_string()) else { continue };
        if !tops.get(&top).copied().unwrap_or(false) {
            continue;
        }
        let to = z.mods().join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&to)?;
            continue;
        }
        if let Some(p) = to.parent() {
            fs::create_dir_all(p)?;
        }
        std::io::copy(&mut entry, &mut fs::File::create(&to)?)?;
    }
    let restored = tops.values().filter(|v| **v).count();
    Ok((restored, tops.len() - restored))
}

fn is_simple_id(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    for e in WalkDir::new(from).into_iter().filter_map(|e| e.ok()) {
        let rel = e.path().strip_prefix(from)?;
        let dest = to.join(rel);
        if e.file_type().is_dir() {
            fs::create_dir_all(&dest)?;
        } else if e.file_type().is_file() {
            if let Some(p) = dest.parent() {
                fs::create_dir_all(p)?;
            }
            fs::copy(e.path(), &dest)?;
        }
    }
    Ok(())
}

/// Rename, falling back to copy+delete across drives.
pub fn move_dir(from: &Path, to: &Path) -> Result<()> {
    if let Some(p) = to.parent() {
        fs::create_dir_all(p)?;
    }
    if to.exists() {
        bail!("{} already exists", to.display());
    }
    if fs::rename(from, to).is_err() {
        copy_dir(from, to)?;
        fs::remove_dir_all(from).ok();
    }
    Ok(())
}

/// Uninstalled mods go to the Recycle Bin so a slip can be undone.
fn remove_dir(p: &Path) -> Result<()> {
    #[cfg(all(windows, not(test)))]
    {
        trash::delete(p).map_err(|e| anyhow!("{e}"))
    }
    #[cfg(not(all(windows, not(test))))]
    {
        fs::remove_dir_all(p).map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn fake_zzmi() -> (PathBuf, ZzmiPaths) {
        let root = std::env::temp_dir().join(format!("zmm-{}", uuid::Uuid::new_v4()));
        let z = ZzmiPaths::new(root.join("ZZMI"));
        fs::create_dir_all(z.mods()).unwrap();
        (root, z)
    }

    fn make_zip(path: &Path, files: &[(&str, &str)]) {
        let f = fs::File::create(path).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        for (n, body) in files {
            zw.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            zw.write_all(body.as_bytes()).unwrap();
        }
        zw.finish().unwrap();
    }

    #[test]
    fn strips_prefixes() {
        assert_eq!(strip_disabled("DISABLED_Foo"), ("Foo".into(), false));
        assert_eq!(strip_disabled("disabled Foo Bar"), ("Foo Bar".into(), false));
        assert_eq!(strip_disabled("DISABLED"), ("DISABLED".into(), true));
        assert_eq!(strip_disabled("Ellen"), ("Ellen".into(), true));
        assert_eq!(folder_name("Ellen: Beach / v2?"), "Ellen Beach v2");
        assert_eq!(folder_name("DISABLED_x"), "x");
    }

    #[test]
    fn adopts_existing_folders() {
        let (root, z) = fake_zzmi();
        fs::create_dir_all(z.mods().join("[Levi] Caesar_Bunny")).unwrap();
        fs::write(z.mods().join("[Levi] Caesar_Bunny/Caesar.ini"), "[TextureOverrideBody]\nhash = abc\n").unwrap();
        fs::create_dir_all(z.mods().join("DISABLED_Velina")).unwrap();
        fs::write(z.mods().join("DISABLED_Velina/preview.png"), "x").unwrap();
        let mut s = Store::load(root.join("library.json"));
        s.reconcile(&z).unwrap();
        assert_eq!(s.lib.mods.len(), 2);
        let caesar = s.lib.mods.iter().find(|m| m.folder == "[Levi] Caesar_Bunny").unwrap().clone();
        assert!(caesar.enabled && caesar.adopted);
        assert_eq!(caesar.name, "[Levi] Caesar Bunny");
        assert_eq!(caesar.inis, vec!["Caesar.ini".to_string()]);
        let velina = s.lib.mods.iter().find(|m| m.folder == "Velina").unwrap().clone();
        assert!(!velina.enabled && velina.preview.is_some());
        assert_eq!(s.lib.profiles[0].enabled, vec![caesar.id.clone()]);

        // Ids survive a reload, and toggles rename folders.
        let mut s = Store::load(root.join("library.json"));
        s.reconcile(&z).unwrap();
        assert!(s.lib.mods.iter().any(|m| m.id == caesar.id));
        s.set_enabled(&z, &velina.id, true).unwrap();
        assert!(z.mods().join("Velina/preview.png").exists());
        s.set_enabled(&z, &caesar.id, false).unwrap();
        assert!(z.mods().join("DISABLED_[Levi] Caesar_Bunny/Caesar.ini").exists());

        // Folder removed by hand: forgotten.
        fs::remove_dir_all(z.mods().join("Velina")).unwrap();
        s.reconcile(&z).unwrap();
        assert_eq!(s.lib.mods.len(), 1);
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn install_toggle_profiles_uninstall() {
        let (root, z) = fake_zzmi();
        let staging = root.join("staging");
        let mut s = Store::load(root.join("library.json"));

        let zp = root.join("a.zip");
        make_zip(&zp, &[("Ellen Red/Ellen.ini", "[TextureOverrideA]\nhash = 111\n"), ("Ellen Red/a.dds", "x"), ("Ellen Blue/Ellen.ini", "[TextureOverrideA]\nhash = 111\n")]);
        let st = stage(&staging, &zp).unwrap();
        assert_eq!(st.scan.options.len(), 2);
        let meta = InstallMeta { name: "Ellen: Colours".into(), ..Default::default() };
        let m = s.finalize(&z, &staging, &st.staging_id, &[1], meta.clone(), true).unwrap();
        assert!(z.mods().join("Ellen Colours/Ellen.ini").exists());
        assert!(z.mods().join("Ellen Colours/a.dds").exists());
        assert_eq!(s.lib.profiles[0].enabled, vec![m.id.clone()]);

        // Same name again gets its own folder; both enabled -> hash conflict.
        let st = stage(&staging, &zp).unwrap();
        let m2 = s.finalize(&z, &staging, &st.staging_id, &[0, 1], meta, true).unwrap();
        assert_eq!(m2.folder, "Ellen Colours (2)");
        assert!(z.mods().join("Ellen Colours (2)/Ellen Blue/Ellen.ini").exists());
        assert_eq!(s.conflicts(&z).len(), 1);
        assert_eq!(s.clashes_with(&z, &m.id).unwrap(), vec![m2.id.clone()]);

        s.set_enabled(&z, &m2.id, false).unwrap();
        assert!(s.conflicts(&z).is_empty());

        let p2 = s.create_profile("Empty", false).unwrap();
        s.apply_profile(&z, &p2.id).unwrap();
        assert!(z.mods().join("DISABLED_Ellen Colours").exists());
        s.apply_profile(&z, "default").unwrap();
        assert!(z.mods().join("Ellen Colours").exists());

        s.vanilla(&z).unwrap();
        assert!(!z.mods().join("Ellen Colours").exists());
        s.reconcile(&z).unwrap();
        s.modded(&z).unwrap();
        assert!(z.mods().join("Ellen Colours").exists());

        s.uninstall(&z, &m.id).unwrap();
        assert!(!z.mods().join("Ellen Colours").exists());
        assert_eq!(s.lib.mods.len(), 1);
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn keys_and_hashes() {
        let ini = "; Press 1 to swap outfits\n[KeySwap]\ncondition = $active == 1\nkey = no_ctrl 1\nkey = XB_LEFT_SHOULDER\nback = 2\ntype = cycle\n$swapvar = 0,1,2\n\n[KeyNoKey]\ntype = toggle\n\n[TextureOverrideBody]\nhash = AbC123 ; body\n[TextureOverrideHelp]\nhash = 999\nmatch_priority = 100\n";
        let k = parse_keys(ini, "a.ini");
        assert_eq!(k.len(), 1);
        assert_eq!(k[0].key, "no_ctrl 1 or XB_LEFT_SHOULDER");
        assert_eq!(k[0].back, "2");
        assert_eq!(k[0].kind, "cycle");
        assert_eq!(k[0].comment, "Press 1 to swap outfits");
        assert_eq!(k[0].vars, vec!["$swapvar = 0,1,2".to_string()]);
        let h = texture_hashes(ini);
        assert_eq!(h, HashSet::from(["abc123".to_string()]));

        // Commented-out code and bare value lists aren't descriptions.
        let ini = ";$muscles = 0,0,0,0\n[KeyMuscles]\nkey = 6\n$muscles = 0,1\n; ,3,3\n[KeyTop]\nkey = VK_UP\n; Cycle tops\n[KeyTop2]\nkey = 7\n";
        let k = parse_keys(ini, "a.ini");
        assert_eq!(k.iter().map(|k| k.comment.as_str()).collect::<Vec<_>>(), vec!["", "", "Cycle tops"]);
    }

    #[test]
    fn overlay_lists_enabled_mods_with_keys() {
        let (root, z) = fake_zzmi();
        let key = "[KeySwap]\nkey = VK_UP\ntype = cycle\n$swap = 0,1\n";
        for (dir, ini) in [("Zed", key), ("Alpha", key), ("NoKeys", "[TextureOverrideA]\nhash = 1\n"), ("DISABLED_Off", key)] {
            fs::create_dir_all(z.mods().join(dir)).unwrap();
            fs::write(z.mods().join(dir).join("m.ini"), ini).unwrap();
        }
        // Keys inside a DISABLED sub-folder of an enabled mod don't load either.
        fs::create_dir_all(z.mods().join("Zed/DISABLED_alt")).unwrap();
        fs::write(z.mods().join("Zed/DISABLED_alt/x.ini"), key).unwrap();
        let mut s = Store::load(root.join("library.json"));
        s.reconcile(&z).unwrap();
        let o = s.overlay_keys(&z);
        assert_eq!(o.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), vec!["Alpha", "Zed"]);
        assert_eq!(o[1].keys.len(), 1);
        assert_eq!(o[1].keys[0].key, "VK_UP");
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn shader_fixes_mods() {
        let (root, z) = fake_zzmi();
        let staging = root.join("staging");
        let mut s = Store::load(root.join("library.json"));
        // Like "Censor Remover": no .ini, only ShaderFixes files and a readme.
        let zp = root.join("cr.zip");
        make_zip(&zp, &[("README.txt", "x"), ("ShaderFixes/aa-ps_replace.txt", "A"), ("ShaderFixes/aa-ps_replace.bin", "B")]);
        let st = stage(&staging, &zp).unwrap();
        assert_eq!(st.scan.options.len(), 1);
        assert_eq!(st.scan.options[0].shader_fixes, 2);
        let meta = InstallMeta { name: "Censor Remover".into(), ..Default::default() };
        let m = s.finalize(&z, &staging, &st.staging_id, &[0], meta, true).unwrap();
        assert_eq!(m.shader_fixes, 2);
        let sf = z.shader_fixes();
        assert_eq!(fs::read_to_string(sf.join("aa-ps_replace.txt")).unwrap(), "A");
        assert!(sf.join("aa-ps_replace.bin").exists());

        // A file the user put there by hand is never touched.
        fs::write(sf.join("manual-ps_replace.txt"), "M").unwrap();
        s.set_enabled(&z, &m.id, false).unwrap();
        assert!(!sf.join("aa-ps_replace.txt").exists());
        assert!(sf.join("manual-ps_replace.txt").exists());
        s.set_enabled(&z, &m.id, true).unwrap();
        assert!(sf.join("aa-ps_replace.txt").exists());

        // Vanilla launch removes them, modded puts them back.
        s.vanilla(&z).unwrap();
        assert!(!sf.join("aa-ps_replace.bin").exists());
        s.modded(&z).unwrap();
        assert!(sf.join("aa-ps_replace.bin").exists());

        s.uninstall(&z, &m.id).unwrap();
        assert!(!sf.join("aa-ps_replace.txt").exists());
        assert!(sf.join("manual-ps_replace.txt").exists());
        assert!(s.lib.shader_owned.is_empty());

        // Same files already installed by hand: adopted. A different file: reported, not overwritten.
        fs::write(sf.join("aa-ps_replace.txt"), "A").unwrap();
        fs::write(sf.join("aa-ps_replace.bin"), "OTHER").unwrap();
        let st = stage(&staging, &zp).unwrap();
        let meta = InstallMeta { name: "Censor Remover".into(), ..Default::default() };
        let e = s.finalize(&z, &staging, &st.staging_id, &[0], meta, true).unwrap_err().to_string();
        assert!(e.contains("aa-ps_replace.bin"), "{e}");
        assert_eq!(fs::read_to_string(sf.join("aa-ps_replace.bin")).unwrap(), "OTHER");
        assert_eq!(s.lib.shader_owned.len(), 1);
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn game_patch_flags_older_mods() {
        let (root, z) = fake_zzmi();
        fs::create_dir_all(z.mods().join("Old")).unwrap();
        fs::write(z.mods().join("Old/a.ini"), "x").unwrap();
        let mut s = Store::load(root.join("library.json"));
        s.reconcile(&z).unwrap();
        s.note_game_version("2.3.0").unwrap();
        assert!(s.lib.patch.is_none() && s.maybe_broken().is_empty());
        s.lib.mods[0].installed_at = Utc::now() - chrono::Duration::days(3);
        s.note_game_version("2.4.0").unwrap();
        let old = s.lib.mods[0].id.clone();
        assert_eq!(s.maybe_broken(), vec![old.clone()]);
        assert_eq!(s.lib.patch.as_ref().unwrap().from, "2.3.0");
        s.patch_ok(&[old]).unwrap();
        assert!(s.maybe_broken().is_empty());
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn backup_and_restore() {
        let (root, z) = fake_zzmi();
        fs::create_dir_all(z.mods().join("A")).unwrap();
        fs::write(z.mods().join("A/a.ini"), "x").unwrap();
        fs::create_dir_all(z.mods().join("DISABLED_B")).unwrap();
        fs::write(z.mods().join("DISABLED_B/b.ini"), "x").unwrap();
        let zp = root.join("backup.zip");
        assert_eq!(backup_mods(&z, &zp).unwrap(), 2);
        assert_eq!(restore_mods(&z, &zp).unwrap(), (0, 2));
        fs::remove_dir_all(z.mods().join("A")).unwrap();
        assert_eq!(restore_mods(&z, &zp).unwrap(), (1, 1));
        assert!(z.mods().join("A/a.ini").exists());
        fs::remove_dir_all(root).ok();
    }
}
