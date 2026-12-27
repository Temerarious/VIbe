//! The Tools section's commands: profiles (`core::profiles`) and Save Garage
//! (`core::savegarage`), whose page is shown in a webview of its own over the
//! Save Garage tab, or in a window of its own.

use std::path::PathBuf;

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, State, Url, WebviewBuilder, WebviewUrl,
    WebviewWindowBuilder,
    async_runtime,
    webview::{DownloadEvent, NewWindowResponse},
};
use VIbe_launcher_core::{
    cleanup,
    config::{self, Config},
    process,
    profiles::{self, ProfileEdit, ProfilesChange},
    save_manager,
    savegarage, settings,
};

use crate::{Launcher, Reply, bridge, reply, settings_write};

/// The webview over the Save Garage tab.
const VIEW: &str = "save-garage";
/// Save Garage in a window of its own.
const WINDOW: &str = "save-garage-window";

// ---------------------------------------------------------------------------
// Profiles

/// Keeps the config a profile change leaves (its data folder and profile).
fn keep(state: &Launcher, before: &Config, change: Result<ProfilesChange>) -> Result<ProfilesChange> {
    let change = change?;
    if &change.config != before {
        let _lock = settings_write(&state.settings_io).map_err(anyhow::Error::msg)?;
        change.config.save(&state.base)?;
    }
    Ok(change)
}

#[tauri::command]
pub fn profiles_view(state: State<'_, Launcher>, config: Config) -> Reply<ProfilesChange> {
    reply(keep(&state, &config, profiles::view(&state.base, &config)))
}

#[tauri::command]
pub fn profile_create(state: State<'_, Launcher>, config: Config, edit: ProfileEdit) -> Reply<ProfilesChange> {
    reply(keep(&state, &config, profiles::create(&state.base, &config, &edit)))
}

#[tauri::command]
pub fn profile_update(
    state: State<'_, Launcher>,
    config: Config,
    id: String,
    edit: ProfileEdit,
) -> Reply<ProfilesChange> {
    reply(keep(&state, &config, profiles::update(&state.base, &config, &id, &edit)))
}

#[tauri::command]
pub async fn profile_select(
    app: AppHandle,
    state: State<'_, Launcher>,
    config: Config,
    id: String,
) -> Reply<ProfilesChange> {
    if state.runner.kind() == Some(process::Kind::Play) {
        return Err("Close the game before you switch profiles.".into());
    }
    // Save Garage edits one profile's saves: it starts again for the next.
    if state.save_garage.running() {
        close_views(&app);
        let service = state.save_garage.clone();
        let _ = async_runtime::spawn_blocking(move || service.stop()).await;
    }
    reply(keep(&state, &config, profiles::select(&state.base, &config, &id)))
}

#[tauri::command]
pub fn profile_delete(state: State<'_, Launcher>, config: Config, id: String) -> Reply<ProfilesChange> {
    reply((|| {
        let editing = state.save_garage.status(&state.base).data_dir;
        let view = profiles::view(&state.base, &config)?;
        let target = view.view.profiles.iter().find(|p| p.id == id);
        if let (Some(editing), Some(target)) = (editing, target) {
            ensure!(
                !editing.starts_with(&target.data_dir),
                "Close Save Garage before you delete this profile: it has the profile's saves open."
            );
        }
        keep(&state, &config, profiles::delete(&state.base, &config, &id))
    })())
}

// ---------------------------------------------------------------------------
// Save Garage

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveGarageState {
    #[serde(flatten)]
    status: savegarage::Status,
    /// Shown in its own window.
    window: bool,
}

fn status_of(app: &AppHandle, state: &Launcher) -> SaveGarageState {
    SaveGarageState {
        status: state.save_garage.status(&state.base),
        window: app.get_webview_window(WINDOW).is_some(),
    }
}

#[tauri::command]
pub fn save_garage_status(app: AppHandle, state: State<'_, Launcher>) -> SaveGarageState {
    status_of(&app, &state)
}

#[tauri::command]
pub async fn save_garage_latest() -> Reply<savegarage::Latest> {
    async_runtime::spawn_blocking(|| reply(savegarage::latest()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn save_garage_install(app: AppHandle, state: State<'_, Launcher>) -> Reply<String> {
    let service = state.save_garage.clone();
    let base = state.base.clone();
    let events = bridge(&app);
    let operations = state.operations.clone();
    async_runtime::spawn_blocking(move || {
        let _operation = operations
            .try_lock()
            .map_err(|_| "Another download is in progress".to_owned())?;
        reply(service.install(&events, &base))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn save_garage_start(
    app: AppHandle,
    state: State<'_, Launcher>,
    config: Config,
) -> Reply<SaveGarageState> {
    if state.runner.busy() {
        return Err("Close the game before you open Save Garage, so the two never write a save at once.".into());
    }
    let own = settings::base_data_dir(&config.paths.data_dir);
    let data_dir = config::data_dir(&own).map_err(|e| format!("{e:#}"))?;
    let service = state.save_garage.clone();
    let base = state.base.clone();
    let log = state.base.join("logs").join("save-garage.log");
    let status = async_runtime::spawn_blocking(move || service.start(&base, &data_dir, &log))
        .await
        .map_err(|e| e.to_string())?;
    let status = reply(status)?;
    watch(app.clone(), state.save_garage.clone(), state.base.clone(), status.port);
    Ok(status_of(&app, &state))
}

/// Tells the page when the engine ends on its own (its Quit button, say).
fn watch(app: AppHandle, service: savegarage::Service, base: PathBuf, port: Option<u16>) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            if !service.running() || service.status(&base).port != port {
                break;
            }
        }
        if !service.running() {
            close_views(&app);
        }
        let _ = tauri::Emitter::emit(&app, "save-garage-status", ());
    });
}

#[tauri::command]
pub async fn save_garage_stop(app: AppHandle, state: State<'_, Launcher>) -> Reply<SaveGarageState> {
    close_views(&app);
    let service = state.save_garage.clone();
    let _ = async_runtime::spawn_blocking(move || service.stop()).await;
    Ok(status_of(&app, &state))
}

#[tauri::command]
pub fn save_garage_open_folder(state: State<'_, Launcher>) -> Reply<()> {
    reply((|| {
        let folder = savegarage::install_dir(&state.base);
        ensure!(folder.is_dir(), "Save Garage is not installed yet.");
        crate::open_directory(&folder)
    })())
}

/// Where the page's webview goes, in the window's logical pixels.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

fn close_views(app: &AppHandle) {
    if let Some(view) = app.get_webview(VIEW) {
        let _ = view.close();
    }
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.close();
    }
}

/// Whether `url` is the running engine's own page.
fn own_page(url: &Url, port: u16) -> bool {
    url.scheme() == "http"
        && matches!(url.host_str(), Some("127.0.0.1") | Some("localhost"))
        && url.port() == Some(port)
}

/// A link of the page's to another site opens in the browser.
fn open_outside(url: &Url) {
    if url.scheme() != "https" || url.host_str().is_none() {
        return;
    }
    let Some(windir) = std::env::var_os("WINDIR") else { return };
    let _ = process::command(PathBuf::from(windir).join("explorer.exe")).arg(url.as_str()).spawn();
}

fn page_url(state: &Launcher) -> Result<(Url, u16)> {
    let status = state.save_garage.status(&state.base);
    let (Some(url), Some(port)) = (status.url, status.port) else {
        bail!("Save Garage is not running.");
    };
    Ok((url.parse().context("Save Garage's address")?, port))
}

/// The page's webview: links to other sites go to the browser, files it
/// saves go to Downloads and are named to the launcher.
fn builder(app: &AppHandle, state: &Launcher, label: &str, url: Url, port: u16) -> WebviewBuilder<tauri::Wry> {
    let downloads = app.clone();
    WebviewBuilder::new(label, WebviewUrl::External(url))
        .data_directory(state.base.join("webview"))
        // Save Garage takes save files dropped on its page.
        .disable_drag_drop_handler()
        .on_navigation(move |url| {
            if own_page(url, port) {
                return true;
            }
            open_outside(url);
            false
        })
        .on_new_window(move |url, _| {
            open_outside(&url);
            NewWindowResponse::Deny
        })
        .on_download(move |_, event| on_download(&downloads, event))
}

/// A file the page saved (an exported save): it goes to Downloads, and the
/// launcher says where.
fn on_download(app: &AppHandle, event: DownloadEvent<'_>) -> bool {
    if let DownloadEvent::Finished { path, success, .. } = event {
        let _ = tauri::Emitter::emit(
            app,
            "save-garage-download",
            serde_json::json!({ "path": path, "success": success }),
        );
    }
    true
}

/// Shows the page over the Save Garage tab at `bounds`, or hides it.
#[tauri::command]
pub async fn save_garage_view(
    app: AppHandle,
    state: State<'_, Launcher>,
    bounds: Option<Bounds>,
) -> Reply<()> {
    reply((|| {
        let existing = app.get_webview(VIEW);
        let shown = bounds.filter(|b| b.width >= 1.0 && b.height >= 1.0 && b.x.is_finite() && b.y.is_finite());
        let Some(bounds) = shown else {
            if let Some(view) = existing {
                view.hide()?;
            }
            return Ok(());
        };
        let (url, port) = page_url(&state)?;
        let position = LogicalPosition::new(bounds.x, bounds.y);
        let size = LogicalSize::new(bounds.width, bounds.height);
        if let Some(view) = existing {
            if view.url().is_ok_and(|u| own_page(&u, port)) {
                view.set_position(position)?;
                view.set_size(size)?;
                view.show()?;
                return Ok(());
            }
            view.close()?;
        }
        let main = app.get_webview_window("main").context("No launcher window")?;
        let window = main.as_ref().window();
        window.add_child(builder(&app, &state, VIEW, url, port), position, size)?;
        Ok(())
    })())
}

/// Opens the page in a window of its own (or brings it forward).
#[tauri::command]
pub async fn save_garage_window(app: AppHandle, state: State<'_, Launcher>) -> Reply<()> {
    reply((|| {
        if let Some(window) = app.get_webview_window(WINDOW) {
            window.unminimize()?;
            window.set_focus()?;
            return Ok(());
        }
        let (url, port) = page_url(&state)?;
        if let Some(view) = app.get_webview(VIEW) {
            view.hide()?;
        }
        let downloads = app.clone();
        let window = WebviewWindowBuilder::new(&app, WINDOW, WebviewUrl::External(url))
            .title("Save Garage")
            .inner_size(1280.0, 820.0)
            .min_inner_size(900.0, 600.0)
            .data_directory(state.base.join("webview"))
            .disable_drag_drop_handler()
            .on_navigation(move |url| {
                if own_page(url, port) {
                    return true;
                }
                open_outside(url);
                false
            })
            .on_new_window(move |url, _| {
                open_outside(&url);
                NewWindowResponse::Deny
            })
            .on_download(move |_, event| on_download(&downloads, event))
            .build()?;
        let page = app.clone();
        window.on_window_event(move |event| {
            if let tauri::WindowEvent::Destroyed = event {
                let _ = tauri::Emitter::emit(&page, "save-garage-status", ());
            }
        });
        Ok(())
    })())
}

/// The launcher is closing: the engine ends with it.
pub fn on_close(state: &Launcher) {
    state.save_garage.release();
}

// ---------------------------------------------------------------------------
// Shader clean-up and the saves with their backups

/// Runs `work` off the window's thread while nothing else changes the
/// title's files: no launcher operation, no title or shader preparation and,
/// for the saves, no Save Garage.
async fn alone<T: Send + 'static>(
    state: &Launcher,
    saves: bool,
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Reply<T> {
    let state = state.clone();
    async_runtime::spawn_blocking(move || {
        let _operation =
            state.operations.try_lock().map_err(|_| "Another launcher operation is in progress".to_owned())?;
        if state.runner.busy() {
            return Err("Stop the current operation first.".into());
        }
        if saves && state.save_garage.running() {
            return Err("Close Save Garage first: it has these saves open.".into());
        }
        reply(work())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn cache_usage(cache_dir: PathBuf) -> Reply<cleanup::Amount> {
    async_runtime::spawn_blocking(move || reply(cleanup::usage(&cache_dir))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn cache_clean(
    state: State<'_, Launcher>,
    cache_dir: PathBuf,
) -> Reply<cleanup::Cleaned> {
    alone(&state, false, move || cleanup::clean(&cache_dir)).await
}

#[tauri::command]
pub async fn saves_list(data_dir: PathBuf) -> Reply<save_manager::Saves> {
    async_runtime::spawn_blocking(move || {
        reply(save_manager::list(&data_dir, save_manager::save_garage_backups().as_deref()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn saves_back_up(state: State<'_, Launcher>, data_dir: PathBuf) -> Reply<PathBuf> {
    alone(&state, true, move || save_manager::back_up(&data_dir)).await
}

#[tauri::command]
pub async fn saves_restore(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    id: String,
    save_garage: bool,
) -> Reply<()> {
    alone(&state, true, move || {
        save_manager::restore(&data_dir, save_manager::save_garage_backups().as_deref(), &id, save_garage)
    })
    .await
}

#[tauri::command]
pub async fn saves_delete_backup(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    id: String,
    save_garage: bool,
) -> Reply<()> {
    alone(&state, true, move || {
        save_manager::delete_backup(&data_dir, save_manager::save_garage_backups().as_deref(), &id, save_garage)
    })
    .await
}

#[tauri::command]
pub async fn saves_delete(state: State<'_, Launcher>, data_dir: PathBuf, path: PathBuf) -> Reply<()> {
    alone(&state, true, move || save_manager::delete_save(&data_dir, &path)).await
}

/// Opens the saves' folder, or a listed backup's.
#[tauri::command]
pub fn saves_open_folder(data_dir: PathBuf, id: Option<String>, save_garage: bool) -> Reply<()> {
    reply((|| {
        let saves = save_manager::list(&data_dir, save_manager::save_garage_backups().as_deref())?;
        let path = match id {
            None => saves.path,
            Some(id) => {
                let found = saves.backups.into_iter().find(|b| b.id == id && b.save_garage == save_garage);
                found.context("That backup is gone. Refresh the list.")?.path
            }
        };
        ensure!(path.is_dir(), "There are no saves to back up yet.");
        crate::open_directory(&path)
    })())
}
