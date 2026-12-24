#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// The launcher's backend (paths, PC checks, downloads, settings, bindings,
// mods, save import, updates, starting VIbe) is its own crate, `core/`.
// This file is the window.
mod tools;

use VIbe_launcher_core::{
    self as core, bases, bindings, config, hardware, mods, pcsetup, process, runtimes, save_import, savegarage,
    settings, store, updater,
};

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result, ensure};
use config::{Config, LaunchOptions, validate_path};
use serde::Serialize;
use settings::Values;
use tauri::{AppHandle, Manager, State, WindowEvent, async_runtime};

#[derive(Clone)]
pub(crate) struct Launcher {
    base: PathBuf,
    operations: Arc<Mutex<()>>,
    settings_io: Arc<Mutex<bool>>,
    runner: process::Runner,
    save_garage: savegarage::Service,
}

pub(crate) type Reply<T> = std::result::Result<T, String>;

/// The backend's end of this window: its events go to the page, its requests
/// to minimise, restore or focus go to the window, and its exit (after an
/// update) closes the launcher.
pub(crate) fn bridge(app: &AppHandle) -> core::AppHandle {
    let app = app.clone();
    core::AppHandle::new(move |event: core::Event| match event.name.as_str() {
        "exit" => app.exit(event.payload.as_i64().unwrap_or(0) as i32),
        "window" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = match event.payload.as_str() {
                    Some("minimize") => window.minimize(),
                    Some("restore") => window.unminimize(),
                    Some("focus") => window.set_focus(),
                    _ => Ok(()),
                };
            }
        }
        name => {
            let _ = tauri::Emitter::emit(&app, name, event.payload);
        }
    })
}

pub(crate) fn reply<T>(result: Result<T>) -> Reply<T> {
    result.map_err(|error| format!("{error:#}"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bootstrap {
    app_version: String,
    system_language: Option<String>,
    config: Config,
    config_path: PathBuf,
    default_launch: LaunchOptions,
    single_key_actions: &'static [&'static str],
    definitions: Vec<settings::Definition>,
    notice: Option<String>,
}

#[tauri::command]
fn bootstrap(state: State<'_, Launcher>) -> Bootstrap {
    let (config, notice) = match Config::load(&state.base) {
        Ok(config) => (config, None),
        Err(error) => (Config::initial(&state.base), Some(format!("{error:#}"))),
    };
    Bootstrap {
        app_version: updater::CURRENT_VERSION.to_owned(),
        system_language: config::system_language(),
        config,
        config_path: state.base.join("launcher-config.json"),
        default_launch: LaunchOptions::default(),
        single_key_actions: bindings::SINGLE_KEY_ACTIONS,
        definitions: settings::definitions(),
        notice,
    }
}

/// VIbe's logo for the page, as a `data:` URL: drawn by `build.rs` with the
/// same code as the program's icon.
#[tauri::command]
fn logo() -> String {
    const PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/logo.png"));
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::from("data:image/png;base64,");
    for chunk in PNG.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for k in 0..4 {
            if k <= chunk.len() {
                out.push(DIGITS[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[tauri::command]
fn hardware_info() -> hardware::Hardware {
    hardware::detect()
}

#[tauri::command]
fn check_path(key: String, path: PathBuf) -> Reply<()> {
    reply(validate_path(&key, &path))
}

// The mutex serializes saves. A transition to frozen waits for the last
// writer, then releases the mutex so a late IPC cannot block the UI thread
// (including CloseRequested) during a download.
pub(crate) fn settings_write(io: &Mutex<bool>) -> Reply<std::sync::MutexGuard<'_, bool>> {
    let frozen = io.lock().unwrap();
    if *frozen {
        return Err("An update is in progress".into());
    }
    Ok(frozen)
}

fn freeze_for_update<T>(io: &Mutex<bool>, update: impl FnOnce() -> Result<T>) -> Result<T> {
    *io.lock().unwrap() = true;
    let result = update();
    // On success the replacement process owns settings from now on.
    if result.is_err() {
        *io.lock().unwrap() = false;
    }
    result
}

#[test]
fn updater_drains_saves_rejects_late_writes_and_reopens_only_on_failure() {
    let io = Mutex::new(false);
    let writer = settings_write(&io).unwrap();
    std::thread::scope(|scope| {
        let child = scope.spawn(|| freeze_for_update(&io, || -> Result<()> {
            assert!(settings_write(&io).is_err());
            anyhow::bail!("simulated update failure")
        }));
        assert!(!child.is_finished());
        drop(writer);
        assert!(child.join().unwrap().is_err());
    });
    assert!(settings_write(&io).is_ok());
    freeze_for_update(&io, || Ok(())).unwrap();
    assert!(settings_write(&io).is_err());
}

#[tauri::command]
fn save_config(state: State<'_, Launcher>, config: Config) -> Reply<()> {
    let _lock = settings_write(&state.settings_io)?;
    reply(config.save(&state.base))
}

#[tauri::command]
fn load_settings(state: State<'_, Launcher>, data_dir: PathBuf) -> Reply<Values> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| settings::load(&dir)))
}

#[tauri::command]
fn save_settings(state: State<'_, Launcher>, data_dir: PathBuf, changes: Values) -> Reply<Values> {
    let _lock = settings_write(&state.settings_io)?;
    reply(config::data_dir(&data_dir).and_then(|dir| settings::save(&dir, &changes)))
}

#[tauri::command]
fn load_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
) -> Reply<bindings::BindingsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    reply(bindings::load(&target))
}

#[tauri::command]
fn save_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
    bindings: bindings::Bindings,
) -> Reply<bindings::BindingsPayload> {
    let _lock = settings_write(&state.settings_io)?;
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    reply(bindings::save(&target, bindings))
}

#[tauri::command]
fn reset_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
) -> Reply<bindings::BindingsPayload> {
    let _lock = settings_write(&state.settings_io)?;
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    reply(bindings::reset(&target))
}

#[tauri::command]
fn start_process(
    app: AppHandle,
    state: State<'_, Launcher>,
    config: Config,
    kind: process::Kind,
    changes: Values,
) -> Reply<()> {
    if kind == process::Kind::Play && state.save_garage.running() {
        return Err("Close Save Garage before you play, so the two never write a save at once.".into());
    }
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| "Runtime installation is in progress".to_owned())?;
    let _settings = state.settings_io.lock().unwrap();
    reply(state.runner.start(bridge(&app), &state.base, config, kind, changes))
}

#[tauri::command]
fn stop_process(state: State<'_, Launcher>) -> Reply<()> {
    reply(state.runner.stop())
}

#[tauri::command]
async fn runtime_status(vibe_exe: PathBuf) -> Reply<Vec<runtimes::Status>> {
    async_runtime::spawn_blocking(move || {
        let root = process::runtime_dir(&vibe_exe).ok();
        runtimes::list(root.as_deref())
    })
    .await
    .map_err(|error| error.to_string())
}

fn runtime_operation(
    state: &Launcher,
    exe: &Path,
    action: impl FnOnce(&Path) -> Result<()>,
) -> Result<Vec<runtimes::Status>> {
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| anyhow::anyhow!("An installation is already in progress"))?;
    ensure!(
        !state.runner.busy(),
        "Stop the current VIbe operation before installing runtimes"
    );
    let root = process::runtime_dir(exe)?;
    action(&root)?;
    Ok(runtimes::list(Some(&root)))
}

#[tauri::command]
async fn install_runtimes(
    app: AppHandle,
    state: State<'_, Launcher>,
    vibe_exe: PathBuf,
    id: Option<String>,
) -> Reply<Vec<runtimes::Status>> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply(runtime_operation(&state, &vibe_exe, |root| {
            runtimes::install(&bridge(&app), root, id.as_deref())
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn import_runtime(
    app: AppHandle,
    state: State<'_, Launcher>,
    vibe_exe: PathBuf,
    id: String,
    files: Vec<PathBuf>,
) -> Reply<Vec<runtimes::Status>> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply(runtime_operation(&state, &vibe_exe, |root| {
            runtimes::import(&bridge(&app), root, &id, &files)
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn check_update() -> Reply<updater::UpdateInfo> {
    async_runtime::spawn_blocking(|| reply(updater::check()))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn previous_releases() -> Reply<Vec<updater::UpdateInfo>> {
    async_runtime::spawn_blocking(|| reply(updater::previous_releases()))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn install_update(
    app: AppHandle,
    state: State<'_, Launcher>,
    vibe_exe: PathBuf,
    version: Option<String>,
) -> Reply<updater::UpdateInfo> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply((|| {
            let _operation = state
                .operations
                .try_lock()
                .map_err(|_| anyhow::anyhow!("Another installation or update is already in progress"))?;
            ensure!(
                !state.runner.busy(),
                "Stop VIbe before installing an update"
            );
            freeze_for_update(&state.settings_io, || {
                updater::install_and_restart(&bridge(&app), &state.base, &vibe_exe, version.as_deref())
            })
        })())
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Community links the launcher may open. Only these fixed URLs are accepted.
const COMMUNITY_LINKS: &[(&str, &str)] = &[
    ("vibe-releases", "https://github.com/Temerarious/VIbe/releases"),
    ("nvidia-driver", "https://www.nvidia.com/en-us/geforce/drivers/"),
    // Tools > Save Garage: its project page (core/src/savegarage.rs).
    ("save-garage", "https://github.com/NotHGM/save-garage"),
];

/// The folder `VIbe.exe` runs from (its runtimes, the MFG ini), or the
/// launcher's own folder when VIbe.exe is not chosen yet.
fn runtime_root(state: &Launcher, config: &Config) -> PathBuf {
    process::runtime_dir(&config.paths.VIbe_exe).unwrap_or_else(|_| state.base.clone())
}

#[tauri::command]
async fn pc_checks(state: State<'_, Launcher>, config: Config, console: String, texture: String) -> Reply<Vec<pcsetup::Check>> {
    let root = runtime_root(&state, &config);
    async_runtime::spawn_blocking(move || pcsetup::run_checks(&config, &root, &console, &texture))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn pc_fix(state: State<'_, Launcher>, config: Config, id: String) -> Reply<String> {
    let root = runtime_root(&state, &config);
    let result = async_runtime::spawn_blocking(move || pcsetup::apply(&id, &config, &root))
        .await
        .map_err(|error| error.to_string())?;
    reply(result)
}

#[tauri::command]
fn find_saves(data_dir: PathBuf, extra: Option<PathBuf>) -> Vec<pcsetup::SaveSource> {
    pcsetup::find_saves(&data_dir, extra.as_deref())
}

#[tauri::command]
fn import_saves(state: State<'_, Launcher>, source: PathBuf, data_dir: PathBuf) -> Reply<String> {
    // Match start_process's lock order and hold both locks through the swap.
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| "Another launcher operation is in progress".to_owned())?;
    let _settings = state.settings_io.lock().unwrap();
    if state.runner.busy() {
        return Err("Stop the current operation before importing saves.".into());
    }
    reply(save_import::import_saves(&source, &data_dir))
}

#[tauri::command]
fn open_link(name: String) -> Reply<()> {
    reply((|| {
        let url = COMMUNITY_LINKS
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, url)| *url)
            .context("Unknown link")?;
        open_in_browser(url)
    })())
}

/// The project page of a runtime, by its id: the page never gives an address.
#[tauri::command]
fn open_runtime_page(id: String) -> Reply<()> {
    reply(runtimes::page(&id).and_then(|url| open_in_browser(&url)))
}

fn open_in_browser(url: &str) -> Result<()> {
    let explorer = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .context("The Windows folder could not be located")?
        .join("explorer.exe");
    process::command(explorer)
        .arg(url)
        .spawn()
        .context("Opening the link in your browser")?;
    Ok(())
}

#[tauri::command]
fn list_mods(config: Config) -> mods::ModList {
    mods::list(&config)
}

// Serialize changes with Play, shader preparation, save imports and updates.
fn change_mod<T>(state: &Launcher, change: impl FnOnce() -> Result<T>) -> Reply<T> {
    let _operation = state.operations.try_lock()
        .map_err(|_| "Another launcher operation is in progress".to_owned())?;
    if state.runner.busy() {
        return Err("Stop the current operation before changing mods.".into());
    }
    reply(change())
}

#[tauri::command]
fn check_mods_dir(config: Config, path: PathBuf) -> Reply<PathBuf> {
    reply(mods::validate_extra_dir(&config, &path))
}

#[tauri::command]
fn toggle_mod(state: State<'_, Launcher>, config: Config, path: PathBuf, enabled: bool) -> Reply<PathBuf> {
    change_mod(&state, || mods::set_enabled(&config, &path, enabled))
}

#[tauri::command]
fn toggle_vise(state: State<'_, Launcher>, config: Config, enabled: bool) -> Reply<()> {
    change_mod(&state, || mods::set_vise_enabled(&config, enabled))
}

#[tauri::command]
fn toggle_vise_item(state: State<'_, Launcher>, config: Config, kind: String, name: String, enabled: bool) -> Reply<()> {
    change_mod(&state, || mods::set_vise_item_enabled(&config, &kind, &name, enabled))
}

/// The Mod Store: its catalog, what is installed and the latest releases.
#[tauri::command]
async fn store_view(
    state: State<'_, Launcher>,
    config: Config,
    refresh: bool,
    category: Option<String>,
) -> Reply<store::StoreView> {
    let base = state.base.clone();
    async_runtime::spawn_blocking(move || reply(store::view(&base, &config, refresh, category.as_deref())))
        .await
        .map_err(|error| error.to_string())?
}

/// Installs or updates one store item, with the same locks as mod changes.
#[tauri::command]
async fn store_install(app: AppHandle, state: State<'_, Launcher>, config: Config, id: String) -> Reply<String> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        change_mod(&state, || store::install(&bridge(&app), &state.base, &config, &id))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
fn store_remove(state: State<'_, Launcher>, config: Config, id: String) -> Reply<String> {
    change_mod(&state, || store::remove(&state.base, &config, &id))
}

/// Opens a store item's GitHub page; only repositories the catalog lists.
#[tauri::command]
fn store_open_page(state: State<'_, Launcher>, id: String) -> Reply<()> {
    reply((|| {
        let url = store::page(&state.base, &id)?;
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(url)
            .spawn()
            .context("Opening the page in your browser")?;
        Ok(())
    })())
}

/// Signs the store in to GitHub with a token, so its lookups count against
/// the account's hourly limit and not the PC's.
#[tauri::command]
async fn store_sign_in(state: State<'_, Launcher>, token: String) -> Reply<String> {
    let base = state.base.clone();
    async_runtime::spawn_blocking(move || reply(store::sign_in(&base, &token)))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
fn store_sign_out(state: State<'_, Launcher>) -> Reply<String> {
    reply(store::sign_out(&state.base))
}

/// Opens GitHub's page for a new token (fine-grained, public repositories).
#[tauri::command]
fn store_token_page() -> Reply<()> {
    reply((|| {
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg("https://github.com/settings/personal-access-tokens/new")
            .spawn()
            .context("Opening the page in your browser")?;
        Ok(())
    })())
}

/// Opens the folder that holds the store's catalog.
#[tauri::command]
fn bases_list(state: State<'_, Launcher>, config: Config) -> Vec<bases::BaseView> {
    bases::list(&state.base, &config)
}

#[tauri::command]
async fn bases_check_update(
    state: State<'_, Launcher>,
    config: Config,
    id: Option<String>,
) -> Reply<Vec<bases::BaseView>> {
    let base = state.base.clone();
    async_runtime::spawn_blocking(move || reply(bases::check_update(&base, &config, id.as_deref())))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn bases_install(
    app: AppHandle,
    state: State<'_, Launcher>,
    config: Config,
    id: String,
) -> Reply<Vec<bases::BaseView>> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        change_mod(&state, || bases::install(&bridge(&app), &state.base, &config, &id))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
fn bases_remove(state: State<'_, Launcher>, config: Config, id: String) -> Reply<Vec<bases::BaseView>> {
    change_mod(&state, || bases::remove(&state.base, &config, &id))
}

#[tauri::command]
fn bases_open_page(id: String) -> Reply<()> {
    reply((|| {
        let url = bases::page_url(&id)?;
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(url)
            .spawn()
            .context("Opening the page in your browser")?;
        Ok(())
    })())
}

#[tauri::command]
fn store_open_catalog(state: State<'_, Launcher>) -> Reply<()> {
    let dir = store::catalog_path(&state.base).parent().unwrap().to_owned();
    reply(fs::create_dir_all(&dir).context("Creating the store folder").and_then(|_| open_directory(&dir)))
}

#[tauri::command]
fn open_mods_folder(config: Config, kind: String) -> Reply<()> {
    reply((|| {
        let dir = mods::open_target(&config, &kind)?;
        open_directory(&dir)
    })())
}

pub(crate) fn open_directory(path: &Path) -> Result<()> {
    let explorer = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .context("The Windows folder could not be located")?
        .join("explorer.exe");
    process::command(explorer)
        .arg(path)
        .spawn()
        .with_context(|| format!("Opening {}", path.display()))?;
    Ok(())
}

#[tauri::command]
fn open_logs(state: State<'_, Launcher>) -> Reply<()> {
    let logs = state.base.join("logs");
    reply(fs::create_dir_all(&logs).context("Creating the logs folder").and_then(|_| open_directory(&logs)))
}

#[tauri::command]
fn open_cache(path: PathBuf) -> Reply<()> {
    reply((|| {
        validate_path("cacheDir", &path)?;
        ensure!(path.is_dir(), "The cache folder does not exist yet. Prepare shaders first.");
        open_directory(&path)
    })())
}

#[test]
fn open_cache_rejects_missing_or_relative_paths_without_creating_them() {
    let temp = tempfile::tempdir().unwrap();
    let missing = temp.path().join("missing");
    assert!(open_cache(missing.clone()).is_err());
    assert!(!missing.exists());
    assert!(open_cache(PathBuf::from(".")).is_err());
}

/// The build's identity (`build.rs`), kept in the executable as
/// `VIbe-BUILD-ID:<id>;` for scripts/build-release.ps1 to check.
#[used]
static BUILD_ID: &str = concat!("VIbe-BUILD-ID:", env!("VIbe_BUILD_ID"), ";");

#[cfg(windows)]
fn window_error_message(error: &str, runtime_available: bool) -> String {
    let mut message = format!("VIbe could not open the launcher window.\n\n{error}");
    if !runtime_available {
        message.push_str(
            "\n\nThe launcher uses Microsoft Edge WebView2 to display its interface. \
             Windows could not detect the runtime. Install or repair the Evergreen WebView2 Runtime, \
             then reopen the launcher.\n\nhttps://developer.microsoft.com/en-us/microsoft-edge/webview2/",
        );
    }
    message
}

#[cfg(windows)]
fn show_window_error(error: &tauri::Error) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    use windows::core::{HSTRING, w};

    let message = window_error_message(&error.to_string(), tauri::webview_version().is_ok());
    // The webview failed to open, so there is no parent window or web UI to show this error.
    unsafe {
        let _ = MessageBoxW(None, &HSTRING::from(message), w!("VIbe Launcher"), MB_OK | MB_ICONERROR);
    }
}

#[cfg(all(test, windows))]
#[test]
fn webview_guidance_only_appears_when_runtime_detection_fails() {
    let missing = window_error_message("window creation failed", false);
    assert!(missing.contains("window creation failed"));
    assert!(missing.contains("Evergreen WebView2 Runtime"));
    let other = window_error_message("access denied", true);
    assert!(other.contains("access denied"));
    assert!(!other.contains("WebView2"));
}

/// Keeps game mod proxy DLLs (`winmm.dll`, `dxgi.dll`, etc.) beside the
/// launcher out of its own process. Process-local, so `VIbe.exe` keeps normal
/// mod loading.
#[cfg(windows)]
fn restrict_dll_search() {
    use windows::Win32::System::LibraryLoader::{
        LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
    };
    // SAFETY: documented process-local flag; not inherited by child processes.
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
}

fn main() {
    #[cfg(windows)]
    restrict_dll_search();
    std::hint::black_box(BUILD_ID);
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            updater::cleanup_old_launcher();
            let portable = std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(Path::to_owned))
                .filter(|dir| portable_directory(dir));
            let base = if let Some(dir) = portable {
                dir
            } else {
                app.path().app_config_dir()?
            };
            let webview_data = base.join("webview");
            fs::create_dir_all(&webview_data)?;
            app.manage(Launcher {
                base,
                operations: Arc::default(),
                settings_io: Arc::default(),
                runner: process::Runner::default(),
                save_garage: savegarage::Service::default(),
            });
            let window = &app.config().app.windows[0];
            let result = tauri::WebviewWindowBuilder::from_config(app, window)?
                .data_directory(webview_data)
                .build();
            #[cfg(windows)]
            if let Err(error) = &result {
                show_window_error(error);
            }
            result?;
            Ok(())
        })
        .on_window_event(|window, event| {
            // Save Garage's own window closes on its own.
            if window.label() != "main" {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                if !updater::begin_close() {
                    api.prevent_close();
                    return;
                }
                let _ = window.state::<Launcher>().runner.stop();
                tools::on_close(&window.state::<Launcher>());
            }
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            logo,
            hardware_info,
            check_path,
            save_config,
            load_settings,
            save_settings,
            load_bindings,
            save_bindings,
            reset_bindings,
            start_process,
            stop_process,
            runtime_status,
            install_runtimes,
            import_runtime,
            check_update,
            previous_releases,
            install_update,
            open_logs,
            open_cache,
            list_mods,
            check_mods_dir,
            toggle_mod,
            open_mods_folder,
            toggle_vise,
            toggle_vise_item,
            store_view,
            store_sign_in,
            store_sign_out,
            store_token_page,
            store_install,
            store_remove,
            store_open_page,
            store_open_catalog,
            bases_list,
            bases_check_update,
            bases_install,
            bases_remove,
            bases_open_page,
            open_link,
            open_runtime_page,
            pc_checks,
            pc_fix,
            find_saves,
            import_saves,
            tools::profiles_view,
            tools::profile_create,
            tools::profile_update,
            tools::profile_select,
            tools::profile_delete,
            tools::save_garage_status,
            tools::save_garage_latest,
            tools::save_garage_install,
            tools::save_garage_start,
            tools::save_garage_stop,
            tools::save_garage_open_folder,
            tools::save_garage_view,
            tools::save_garage_window,
            tools::cache_usage,
            tools::cache_clean,
            tools::saves_list,
            tools::saves_back_up,
            tools::saves_restore,
            tools::saves_delete_backup,
            tools::saves_delete,
            tools::saves_open_folder,
        ])
        .run(tauri::generate_context!())
        .expect("VIbe Launcher failed to start");
}

fn portable_directory(dir: &Path) -> bool {
    dir.join("launcher-config.json").is_file() || dir.join("vibe-portable.txt").is_file()
}

#[test]
fn portable_mode_accepts_a_marker_or_an_existing_configuration() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    assert!(!portable_directory(dir));
    let marker = dir.join("vibe-portable.txt");
    fs::write(&marker, b"").unwrap();
    assert!(portable_directory(dir));
    assert!(!dir.join("launcher-config.json").exists());
    fs::remove_file(&marker).unwrap();
    fs::create_dir(&marker).unwrap();
    assert!(!portable_directory(dir));
    fs::write(dir.join("launcher-config.json"), b"{}").unwrap();
    assert!(portable_directory(dir));
}
