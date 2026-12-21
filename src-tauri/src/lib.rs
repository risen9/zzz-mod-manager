mod archive;
mod game;
mod gamebanana;
mod libs;
mod mods;
mod overlay;
mod persist;
mod reload;
mod zzmi;

use futures_util::StreamExt;
use mods::{InstallMeta, InstalledMod, Library, ModHelp, ModSource, Staged, Store};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tokio::io::AsyncWriteExt;
use zzmi::{ZzmiPaths, ZzmiStatus};

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// The ZZMI folder (holds d3dx.ini and Mods).
    pub zzmi_path: Option<String>,
    pub show_adult: bool,
    /// Blur adult thumbnails in the store (only matters when show_adult is on).
    #[serde(default = "yes")]
    pub blur_adult: bool,
    /// Enable mods right after install.
    #[serde(default = "yes")]
    pub auto_enable: bool,
    /// In-game hotkey overlay, shown and hidden with a global hotkey.
    #[serde(default = "yes")]
    pub overlay_enabled: bool,
    /// e.g. "Ctrl+Shift+KeyH" (KeyboardEvent.code names). Empty = default.
    #[serde(default)]
    pub overlay_hotkey: String,
    /// "left" or "right" (default).
    #[serde(default)]
    pub overlay_side: String,
    /// Panel opacity 0.3..1; 0 = default.
    #[serde(default)]
    pub overlay_opacity: f64,
    /// Zenless Zone Zero's folder; empty = ask the XXMI Launcher.
    #[serde(default)]
    pub game_folder: Option<String>,
    /// ZZZ Mod Fixer's exe, opened from the game-update steps.
    #[serde(default)]
    pub fixer_path: Option<String>,
    /// Press F10 in the game after mods change (opt-in).
    #[serde(default)]
    pub auto_reload: bool,
    /// Turning on a skin turns off the same agent's other skins.
    #[serde(default = "yes")]
    pub one_per_agent: bool,
}

impl Settings {
    fn hotkey(&self) -> String {
        let h = self.overlay_hotkey.trim();
        if h.is_empty() { overlay::DEFAULT_HOTKEY.to_string() } else { h.to_string() }
    }
}

/// (Re)register the overlay's global hotkey for these settings.
fn apply_hotkey(app: &AppHandle, s: &Settings) -> CmdResult<()> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let gs = app.global_shortcut();
    gs.unregister_all().ok();
    if !s.overlay_enabled {
        overlay::hide(app);
        return Ok(());
    }
    let hk = s.hotkey();
    gs.register(hk.as_str()).map_err(|e| format!("Couldn't use {hk} for the overlay ({e}). Another app may already use it; pick another key."))
}
fn yes() -> bool {
    true
}

struct AppState {
    data_dir: PathBuf,
    settings: Mutex<Settings>,
    store: Mutex<Store>,
    /// GameBanana (mod id, file id) pairs downloading or installing right now.
    active_downloads: Mutex<std::collections::HashSet<(i64, i64)>>,
}

impl AppState {
    fn settings_path(&self) -> PathBuf {
        self.data_dir.join("settings.json")
    }
    fn save_settings(&self, s: &Settings) -> CmdResult<()> {
        std::fs::create_dir_all(&self.data_dir).map_err(err)?;
        std::fs::write(self.settings_path(), serde_json::to_vec_pretty(s).map_err(err)?).map_err(err)
    }
    fn zzmi(&self) -> CmdResult<ZzmiPaths> {
        let p = self.settings.lock().unwrap().zzmi_path.clone().ok_or("Set your ZZMI folder in Settings first.")?;
        let z = ZzmiPaths::new(p);
        if !z.is_valid() {
            return Err("The ZZMI folder in Settings doesn't look right (no d3dx.ini or Mods folder in it).".into());
        }
        Ok(z)
    }
    fn staging(&self) -> PathBuf {
        self.data_dir.join("staging")
    }
}

// ---------------- settings & ZZMI ----------------

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn update_settings(app: AppHandle, state: State<AppState>, settings: Settings) -> CmdResult<Settings> {
    let mut s = state.settings.lock().unwrap();
    if (s.overlay_enabled, s.hotkey()) != (settings.overlay_enabled, settings.hotkey())
        && let Err(e) = apply_hotkey(&app, &settings)
    {
        apply_hotkey(&app, &s).ok();
        return Err(e);
    }
    *s = settings;
    state.save_settings(&s)?;
    Ok(s.clone())
}

#[tauri::command]
fn detect_zzmi(state: State<AppState>) -> Option<String> {
    let found = zzmi::detect();
    if let Some(p) = &found {
        let mut s = state.settings.lock().unwrap();
        if s.zzmi_path.is_none() {
            s.zzmi_path = Some(p.clone());
            state.save_settings(&s).ok();
        }
    }
    found
}

#[tauri::command]
fn zzmi_status(state: State<AppState>) -> ZzmiStatus {
    let p = state.settings.lock().unwrap().zzmi_path.clone();
    zzmi::status(p.as_deref())
}

#[tauri::command]
fn open_path(app: AppHandle, state: State<AppState>, which: String) -> CmdResult<()> {
    let z = state.zzmi()?;
    let p = match which.as_str() {
        "mods" => {
            std::fs::create_dir_all(z.mods()).map_err(err)?;
            z.mods()
        }
        "zzmi" => z.root.clone(),
        _ => return Err("unknown folder".into()),
    };
    app.opener().open_path(p.to_string_lossy(), None::<&str>).map_err(err)
}

/// Apply the profile (or disable everything for vanilla) and start the game
/// through the XXMI Launcher, which injects ZZMI.
#[tauri::command]
fn launch_game(state: State<AppState>, vanilla: bool) -> CmdResult<()> {
    let z = state.zzmi()?;
    {
        let mut st = state.store.lock().unwrap();
        st.reconcile(&z).map_err(err)?;
        if vanilla { st.vanilla(&z) } else { st.modded(&z) }.map_err(err)?;
    }
    let exe = z.launcher_exe().ok_or("Couldn't find XXMI Launcher.exe next to your ZZMI folder. Start the game from the XXMI Launcher; your mod choices are already applied.")?;
    let mut cmd = std::process::Command::new(&exe);
    cmd.args(["--nogui", "--xxmi", "ZZMI"]);
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    cmd.spawn().map_err(|e| format!("Couldn't start the XXMI Launcher: {e}"))?;
    Ok(())
}

// ---------------- library ----------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LibraryView {
    library: Library,
    conflicts: Vec<mods::Conflict>,
}

#[tauri::command]
fn get_library(state: State<AppState>) -> CmdResult<LibraryView> {
    let mut st = state.store.lock().unwrap();
    let conflicts = match state.zzmi() {
        Ok(z) => {
            st.reconcile(&z).map_err(err)?;
            st.conflicts(&z)
        }
        Err(_) => vec![],
    };
    Ok(LibraryView { library: st.lib.clone(), conflicts })
}

macro_rules! with_store {
    ($state:expr, |$st:ident, $z:ident| $body:expr) => {{
        let $z = $state.zzmi()?;
        let mut $st = $state.store.lock().unwrap();
        $body.map_err(err)
    }};
}

/// After a change to which mods are on: reload them in game if the user wants.
fn changed(state: &AppState) {
    if state.settings.lock().unwrap().auto_reload {
        reload::schedule();
    }
}

#[tauri::command]
fn set_mod_enabled(state: State<AppState>, id: String, enabled: bool) -> CmdResult<()> {
    let r = with_store!(state, |st, z| st.set_enabled(&z, &id, enabled));
    changed(&state);
    r
}

/// Press F10 in the game now (Settings button). False when the game isn't running.
#[tauri::command]
async fn reload_game() -> CmdResult<bool> {
    tauri::async_runtime::spawn_blocking(reload::reload_now).await.map_err(err)?
}

/// Enabled mods that replace the same things as `id`.
#[tauri::command]
fn mod_clashes(state: State<AppState>, id: String) -> CmdResult<Vec<String>> {
    with_store!(state, |st, z| st.clashes_with(&z, &id))
}

#[tauri::command]
fn uninstall_mod(state: State<AppState>, id: String) -> CmdResult<()> {
    let r = with_store!(state, |st, z| st.uninstall(&z, &id));
    changed(&state);
    r
}

/// Shared libraries (RabbitFX, ORFix...) that enabled mods need but nothing
/// loads, or that are loaded twice.
#[tauri::command]
async fn library_issues(state: State<'_, AppState>) -> CmdResult<Vec<libs::LibIssue>> {
    let z = state.zzmi()?;
    let mods: Vec<(String, PathBuf)> = {
        let st = state.store.lock().unwrap();
        st.lib.mods.iter().filter(|m| m.enabled).map(|m| (m.id.clone(), st.dir_of(&z, m))).collect()
    };
    tauri::async_runtime::spawn_blocking(move || libs::check(&libs::core_inis(&z.root), &mods, mods::read_text))
        .await
        .map_err(err)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PatchStatus {
    game_folder: Option<String>,
    version: Option<String>,
    patch: Option<mods::GamePatch>,
    /// Mods installed before the patch and not marked as working.
    maybe_broken: Vec<String>,
}

/// Look at the game's version, note a patch when it changed, and list the
/// mods that may need fixing.
#[tauri::command]
fn game_patch_status(state: State<AppState>) -> CmdResult<PatchStatus> {
    let z = state.zzmi()?;
    let setting = state.settings.lock().unwrap().game_folder.clone();
    let folder = game::find_folder(setting.as_deref(), &z.root);
    let version = folder.as_deref().and_then(game::version);
    let mut st = state.store.lock().unwrap();
    if let Some(v) = &version {
        st.note_game_version(v).map_err(err)?;
    }
    Ok(PatchStatus {
        game_folder: folder.map(|p| p.to_string_lossy().to_string()),
        version,
        patch: st.lib.patch.clone(),
        maybe_broken: st.maybe_broken(),
    })
}

/// Start ZZZ Mod Fixer (the exe picked in Settings) in the Mods folder.
#[tauri::command]
fn open_fixer(state: State<AppState>) -> CmdResult<()> {
    let z = state.zzmi()?;
    let exe = state.settings.lock().unwrap().fixer_path.clone().filter(|p| !p.is_empty()).ok_or("Pick ZZZ Mod Fixer's .exe in Settings first.")?;
    let exe = PathBuf::from(exe);
    if !exe.is_file() {
        return Err(format!("{} isn't there anymore. Pick ZZZ Mod Fixer again in Settings.", exe.display()));
    }
    std::process::Command::new(&exe).current_dir(z.mods()).spawn().map_err(|e| format!("Couldn't start ZZZ Mod Fixer: {e}"))?;
    Ok(())
}

/// Mark mods as working after a game patch (all, when `ids` is empty).
#[tauri::command]
fn patch_mods_ok(state: State<AppState>, ids: Vec<String>) -> CmdResult<()> {
    state.store.lock().unwrap().patch_ok(&ids).map_err(err)
}

#[tauri::command]
fn set_allow_both(state: State<AppState>, id: String, allow: bool) -> CmdResult<()> {
    state.store.lock().unwrap().set_allow_both(&id, allow).map_err(err)
}

#[tauri::command]
fn rename_mod(state: State<AppState>, id: String, name: String) -> CmdResult<()> {
    state.store.lock().unwrap().rename(&id, &name).map_err(err)
}

#[tauri::command]
fn mod_help(state: State<AppState>, id: String) -> CmdResult<ModHelp> {
    let z = state.zzmi()?;
    state.store.lock().unwrap().help(&z, &id).map_err(err)
}

#[tauri::command]
fn open_mod_folder(app: AppHandle, state: State<AppState>, id: String) -> CmdResult<()> {
    let z = state.zzmi()?;
    let dir = {
        let st = state.store.lock().unwrap();
        let m = st.lib.mods.iter().find(|m| m.id == id).ok_or("mod not found")?;
        st.dir_of(&z, m)
    };
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(err)
}

#[tauri::command]
async fn backup_mods(state: State<'_, AppState>, dest: String) -> CmdResult<usize> {
    let z = state.zzmi()?;
    tauri::async_runtime::spawn_blocking(move || mods::backup_mods(&z, std::path::Path::new(&dest))).await.map_err(err)?.map_err(err)
}

#[derive(Serialize)]
struct RestoreResult {
    restored: usize,
    skipped: usize,
}

#[tauri::command]
async fn restore_mods(state: State<'_, AppState>, src: String) -> CmdResult<RestoreResult> {
    let z = state.zzmi()?;
    let (restored, skipped) = tauri::async_runtime::spawn_blocking(move || mods::restore_mods(&z, std::path::Path::new(&src))).await.map_err(err)?.map_err(err)?;
    Ok(RestoreResult { restored, skipped })
}

fn dir_size(p: &std::path::Path) -> u64 {
    walkdir::WalkDir::new(p).into_iter().filter_map(|e| e.ok()).filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()
}

/// Delete leftover downloads and unpacked archives. Returns bytes freed.
#[tauri::command]
fn clear_download_cache(state: State<AppState>) -> u64 {
    let mut freed = 0;
    for d in [state.data_dir.join("downloads"), state.staging()] {
        freed += dir_size(&d);
        std::fs::remove_dir_all(&d).ok();
    }
    freed
}

#[tauri::command]
fn apply_profile(state: State<AppState>, id: String) -> CmdResult<()> {
    let r = with_store!(state, |st, z| st.apply_profile(&z, &id));
    changed(&state);
    r
}

#[tauri::command]
fn create_profile(state: State<AppState>, name: String, copy_current: bool) -> CmdResult<mods::Profile> {
    state.store.lock().unwrap().create_profile(&name, copy_current).map_err(err)
}

#[tauri::command]
fn rename_profile(state: State<AppState>, id: String, name: String) -> CmdResult<()> {
    state.store.lock().unwrap().rename_profile(&id, &name).map_err(err)
}

#[tauri::command]
fn delete_profile(state: State<AppState>, id: String) -> CmdResult<()> {
    state.store.lock().unwrap().delete_profile(&id).map_err(err)
}

// ---------------- in-game overlay ----------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OverlayData {
    mods: Vec<mods::ModKeys>,
    hotkey: String,
    side: String,
    opacity: f64,
}

/// What the overlay window shows: hotkeys of every enabled mod.
#[tauri::command]
fn overlay_data(state: State<AppState>) -> CmdResult<OverlayData> {
    let s = state.settings.lock().unwrap().clone();
    let z = state.zzmi()?;
    let mut st = state.store.lock().unwrap();
    st.reconcile(&z).map_err(err)?;
    Ok(OverlayData {
        mods: st.overlay_keys(&z),
        hotkey: s.hotkey(),
        side: if s.overlay_side == "left" { "left".into() } else { "right".into() },
        opacity: if s.overlay_opacity > 0.0 { s.overlay_opacity.clamp(0.3, 1.0) } else { 0.85 },
    })
}

/// Show or hide the overlay from the app (Settings has a preview button).
/// Async, so the window is built off the main thread (see overlay::toggle).
#[tauri::command]
async fn toggle_overlay(app: AppHandle) {
    overlay::toggle(&app);
}

// ---------------- installing ----------------

/// Install from a local archive or mod folder the user picked.
#[tauri::command]
async fn stage_local(state: State<'_, AppState>, path: String) -> CmdResult<Staged> {
    state.zzmi()?;
    let staging = state.staging();
    let p = PathBuf::from(path);
    tauri::async_runtime::spawn_blocking(move || mods::stage(&staging, &p)).await.map_err(err)?.map_err(err)
}

#[tauri::command]
fn finalize_install(state: State<AppState>, staging_id: String, choices: Vec<usize>, meta: InstallMeta) -> CmdResult<InstalledMod> {
    let enable = state.settings.lock().unwrap().auto_enable;
    let staging = state.staging();
    let r = with_store!(state, |st, z| st.finalize(&z, &staging, &staging_id, &choices, meta, enable));
    changed(&state);
    r
}

#[tauri::command]
fn cancel_install(state: State<AppState>, staging_id: String) -> CmdResult<()> {
    Store::discard_staging(&state.staging(), &staging_id);
    Ok(())
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct DownloadEvent {
    id: String,
    provider: String,
    mod_id: i64,
    file_id: i64,
    name: String,
    /// The mod file being downloaded (a component or variant of the mod).
    file_name: String,
    thumbnail_url: Option<String>,
    /// queued | downloading | extracting | choose | installed | error
    status: String,
    received: u64,
    total: u64,
    error: Option<String>,
    staged: Option<Staged>,
    meta: Option<InstallMeta>,
}

impl DownloadEvent {
    fn new(provider: &str, mod_id: i64, file_id: i64, name: String, thumb: Option<String>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            provider: provider.into(),
            mod_id,
            file_id,
            name,
            file_name: String::new(),
            thumbnail_url: thumb,
            status: "queued".into(),
            received: 0,
            total: 0,
            error: None,
            staged: None,
            meta: None,
        }
    }
}

fn report_error(app: &AppHandle, ev: &mut DownloadEvent, e: anyhow::Error) {
    ev.status = "error".into();
    ev.error = Some(e.to_string());
    app.emit("download", &*ev).ok();
}

/// GameBanana files download directly; the UI already has the metadata.
/// Returns once the download is queued, not when it finishes.
#[tauri::command]
async fn install_from_gamebanana(app: AppHandle, state: State<'_, AppState>, mod_id: i64, file_id: i64, meta: InstallMeta) -> CmdResult<()> {
    // A second click (or a second window of the same mod) must not start the
    // same file twice: both copies would race to install the same folder.
    if !state.active_downloads.lock().unwrap().insert((mod_id, file_id)) {
        let file = meta.source.as_ref().map(|s| s.file_name.clone()).filter(|f| !f.is_empty()).unwrap_or_else(|| meta.name.clone());
        return Err(format!("{file} is already downloading. See Downloads."));
    }
    let mut ev = DownloadEvent::new("gamebanana", mod_id, file_id, meta.name.clone(), meta.thumbnail_url.clone());
    ev.file_name = meta.source.as_ref().map(|s| s.file_name.clone()).unwrap_or_default();
    app.emit("download", &ev).ok();
    let mut meta = meta;
    let file_name = meta.source.as_ref().map(|s| s.file_name.clone()).unwrap_or_default();
    let file_version = meta.source.as_ref().map(|s| s.file_version.clone()).unwrap_or_default();
    meta.source = Some(ModSource { provider: "gamebanana".into(), mod_id, file_id, file_name, file_version });
    // Return as soon as the download is queued so the UI can say it started;
    // progress and the result arrive as "download" events.
    tauri::async_runtime::spawn(async move {
        if let Err(e) = download_and_install(&app, &mut ev, &gamebanana::download_url(file_id), meta).await {
            report_error(&app, &mut ev, e);
        }
        app.state::<AppState>().active_downloads.lock().unwrap().remove(&(mod_id, file_id));
    });
    Ok(())
}

async fn download_and_install(app: &AppHandle, ev: &mut DownloadEvent, url: &str, meta: InstallMeta) -> anyhow::Result<()> {
    let state = app.state::<AppState>();
    let z = state.zzmi().map_err(anyhow::Error::msg)?;

    let res = reqwest::Client::builder()
        .user_agent(concat!("ZZZModManager/", env!("CARGO_PKG_VERSION")))
        .build()?
        .get(url)
        .send()
        .await?
        .error_for_status()?;
    // Prefer the server's file name (it carries the real extension), else the URL's.
    let from_header = res
        .headers()
        .get(reqwest::header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split("filename=").nth(1))
        .map(|f| f.trim_matches(|c| c == '"' || c == ';' || c == ' ').to_string());
    let from_url = res.url().path_segments().and_then(|mut s| s.next_back().map(urlencoding_decode));
    let file_name = from_header
        .or(from_url)
        .filter(|s| !s.is_empty() && !s.contains(['/', '\\']) && s.contains('.'))
        .or_else(|| meta.source.as_ref().map(|s| s.file_name.clone()).filter(|n| n.contains('.')))
        .unwrap_or_else(|| format!("{}-{}.zip", ev.mod_id, ev.file_id));
    let dl_dir = state.data_dir.join("downloads").join(&ev.id);
    tokio::fs::create_dir_all(&dl_dir).await?;
    let dest = dl_dir.join(&file_name);

    ev.total = res.content_length().unwrap_or(0);
    ev.status = "downloading".into();
    app.emit("download", &*ev).ok();
    let mut out = tokio::fs::File::create(&dest).await?;
    let mut stream = res.bytes_stream();
    let mut last = std::time::Instant::now();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        out.write_all(&chunk).await?;
        ev.received += chunk.len() as u64;
        if last.elapsed().as_millis() > 200 {
            app.emit("download", &*ev).ok();
            last = std::time::Instant::now();
        }
    }
    out.flush().await?;
    drop(out);

    ev.status = "extracting".into();
    app.emit("download", &*ev).ok();
    let staging = state.staging();
    let dest2 = dest.clone();
    let staged = tauri::async_runtime::spawn_blocking(move || mods::stage(&staging, &dest2)).await??;
    std::fs::remove_dir_all(&dl_dir).ok();

    if staged.scan.options.len() == 1 {
        let enable = state.settings.lock().unwrap().auto_enable;
        let mut st = state.store.lock().unwrap();
        st.finalize(&z, &state.staging(), &staged.staging_id, &[0], meta, enable)?;
        drop(st);
        changed(&state);
        ev.status = "installed".into();
    } else {
        ev.status = "choose".into();
        ev.staged = Some(staged);
        ev.meta = Some(meta);
    }
    app.emit("download", &*ev).ok();
    app.emit("library-changed", ()).ok();
    Ok(())
}

fn urlencoding_decode(s: &str) -> String {
    url::form_urlencoded::parse(format!("x={s}").as_bytes()).next().map(|(_, v)| v.to_string()).unwrap_or_else(|| s.to_string())
}

#[tauri::command]
async fn gamebanana_get(path: String, query: Vec<(String, String)>) -> CmdResult<Value> {
    gamebanana::get(&path, &query).await.map_err(err)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                w.unminimize().ok();
                w.set_focus().ok();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        // This handler runs on the main thread, where building a
                        // webview deadlocks on Windows and freezes the whole app.
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move { overlay::toggle(&app) });
                    }
                })
                .build(),
        )
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let settings: Settings = std::fs::read_to_string(data_dir.join("settings.json"))
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or(Settings { auto_enable: true, blur_adult: true, overlay_enabled: true, one_per_agent: true, ..Default::default() });
            if let Err(e) = apply_hotkey(app.handle(), &settings) {
                log::warn!("{e}");
            }
            let store = Store::load(data_dir.join("library.json"));
            app.manage(AppState { data_dir, settings: Mutex::new(settings), store: Mutex::new(store), active_downloads: Mutex::default() });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            update_settings,
            detect_zzmi,
            zzmi_status,
            open_path,
            launch_game,
            get_library,
            set_mod_enabled,
            mod_clashes,
            uninstall_mod,
            rename_mod,
            set_allow_both,
            library_issues,
            reload_game,
            game_patch_status,
            patch_mods_ok,
            open_fixer,
            mod_help,
            open_mod_folder,
            backup_mods,
            restore_mods,
            clear_download_cache,
            apply_profile,
            create_profile,
            rename_profile,
            delete_profile,
            stage_local,
            finalize_install,
            cancel_install,
            install_from_gamebanana,
            gamebanana_get,
            overlay_data,
            toggle_overlay,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ZZZ Mod Manager");
}
