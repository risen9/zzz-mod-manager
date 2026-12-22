//! Locating the ZZMI (XXMI Launcher) install and inspecting it.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// Well-known paths inside a ZZMI folder (the one holding d3dx.ini and Mods).
#[derive(Clone)]
pub struct ZzmiPaths {
    pub root: PathBuf,
}

impl ZzmiPaths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
    pub fn mods(&self) -> PathBuf {
        self.root.join("Mods")
    }
    /// Where 3DMigoto loads shader replacements from.
    pub fn shader_fixes(&self) -> PathBuf {
        self.root.join("ShaderFixes")
    }
    /// Where 3DMigoto saves `persist` variables (mods' variant choices).
    pub fn d3dx_user_ini(&self) -> PathBuf {
        self.root.join("d3dx_user.ini")
    }
    pub fn d3dx_ini(&self) -> PathBuf {
        self.root.join("d3dx.ini")
    }
    /// The XXMI Launcher keeps ZZMI in `<launcher>\ZZMI`, and its exe in
    /// `<launcher>\Resources\Bin`.
    pub fn launcher_exe(&self) -> Option<PathBuf> {
        let base = self.root.parent()?;
        ["Resources\\Bin\\XXMI Launcher.exe", "Resources/Bin/XXMI Launcher.exe", "XXMI Launcher.exe"]
            .iter()
            .map(|p| base.join(p))
            .find(|p| p.is_file())
    }
    pub fn is_valid(&self) -> bool {
        self.d3dx_ini().is_file() || self.mods().is_dir()
    }
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct ZzmiStatus {
    pub zzmi_path: Option<String>,
    pub valid: bool,
    pub mods_dir_exists: bool,
    pub d3dx_ini: bool,
    pub d3d11_dll: bool,
    pub launcher: Option<String>,
    /// d3dx.ini skips folders starting with DISABLED (what this app relies on).
    pub excludes_disabled: bool,
}

pub fn status(path: Option<&str>) -> ZzmiStatus {
    let Some(p) = path else { return ZzmiStatus::default() };
    let z = ZzmiPaths::new(p);
    let ini = std::fs::read_to_string(z.d3dx_ini()).unwrap_or_default().to_lowercase();
    ZzmiStatus {
        zzmi_path: Some(p.to_string()),
        valid: z.is_valid(),
        mods_dir_exists: z.mods().is_dir(),
        d3dx_ini: z.d3dx_ini().is_file(),
        d3d11_dll: z.root.join("d3d11.dll").is_file(),
        launcher: z.launcher_exe().map(|p| p.to_string_lossy().to_string()),
        excludes_disabled: ini.is_empty() || ini.lines().any(|l| l.trim().replace(' ', "").starts_with("exclude_recursive=disabled")),
    }
}

/// Look for ZZMI under the XXMI Launcher's usual home for every Windows user
/// on this PC (the launcher installs per user), then a few common spots.
pub fn detect() -> Option<String> {
    candidates().into_iter().find(|c| ZzmiPaths::new(c).is_valid()).map(|p| p.to_string_lossy().to_string())
}

fn candidates() -> Vec<PathBuf> {
    let mut out = vec![];
    if let Some(appdata) = std::env::var_os("APPDATA") {
        out.push(Path::new(&appdata).join("XXMI Launcher").join("ZZMI"));
    }
    #[cfg(windows)]
    {
        if let Ok(rd) = std::fs::read_dir("C:\\Users") {
            for e in rd.filter_map(|e| e.ok()) {
                out.push(e.path().join("AppData\\Roaming\\XXMI Launcher\\ZZMI"));
            }
        }
        for letter in b'C'..=b'Z' {
            let drive = format!("{}:\\", letter as char);
            for sub in ["XXMI Launcher\\ZZMI", "Games\\XXMI Launcher\\ZZMI", "XXMI\\ZZMI", "ZZMI", "Games\\ZZMI"] {
                out.push(Path::new(&drive).join(sub));
            }
        }
    }
    #[cfg(not(windows))]
    if let Some(home) = std::env::var_os("HOME") {
        out.push(Path::new(&home).join("XXMI Launcher").join("ZZMI"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_reads_d3dx() {
        let root = std::env::temp_dir().join(format!("zmm-zzmi-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("Mods")).unwrap();
        std::fs::write(root.join("d3dx.ini"), "[Include]\ninclude_recursive = Mods\nexclude_recursive = DISABLED*\n").unwrap();
        let s = status(Some(root.to_str().unwrap()));
        assert!(s.valid && s.d3dx_ini && s.excludes_disabled && !s.d3d11_dll);
        std::fs::remove_dir_all(root).ok();
    }
}
