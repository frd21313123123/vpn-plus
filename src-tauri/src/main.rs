// Prevents additional console window on Windows in release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_update;
mod sys_utils;
mod profile_manager;
mod config_builder;
mod core_manager;

use std::sync::Arc;
use tokio::sync::Mutex;
use tauri::{AppHandle, Emitter, State};
use core_manager::{VpnCoreManager, VpnStatus};
use profile_manager::{AppConfig, Profile};

#[tauri::command]
fn get_admin_status() -> bool {
    sys_utils::is_admin()
}

#[tauri::command]
async fn download_deps(app_handle: AppHandle) -> Result<(), String> {
    let app = app_handle.clone();
    sys_utils::check_and_download_dependencies(&app_handle, move |msg| {
        let _ = app.emit("download-progress", msg);
    }).await
}

#[tauri::command]
fn get_config() -> Result<AppConfig, String> {
    Ok(profile_manager::load_config())
}

#[tauri::command]
fn save_app_config(mode: String, dns_server: String) -> Result<(), String> {
    let mut config = profile_manager::load_config();
    config.mode = mode;
    config.dns_server = dns_server;
    profile_manager::save_config(&config)
}

#[tauri::command]
fn import_profile_string(input_str: String) -> Result<Profile, String> {
    let profile = profile_manager::parse_profile_string(&input_str)?;
    let mut config = profile_manager::load_config();
    config.profiles.push(profile.clone());
    profile_manager::save_config(&config)?;
    Ok(profile)
}

#[tauri::command]
async fn import_subscription(url: String) -> Result<Vec<Profile>, String> {
    let imported = profile_manager::fetch_and_parse_subscription(&url).await?;
    let mut config = profile_manager::load_config();
    
    // Deduplicate: remove existing profiles with matching server:port endpoints
    for p_new in &imported {
        config.profiles.retain(|p_old| {
            !(p_old.server == p_new.server && p_old.port == p_new.port)
        });
        config.profiles.push(p_new.clone());
    }
    
    profile_manager::save_config(&config)?;
    Ok(imported)
}

#[tauri::command]
fn set_active_profile(id: String) -> Result<(), String> {
    let mut config = profile_manager::load_config();
    config.active_profile_id = Some(id);
    profile_manager::save_config(&config)
}

#[tauri::command]
fn add_profile(profile: Profile) -> Result<(), String> {
    let mut config = profile_manager::load_config();
    config.profiles.retain(|p| p.id != profile.id);
    
    // If the active profile was updated, preserve its active status
    let _is_active = config.active_profile_id == Some(profile.id.clone());
    
    config.profiles.push(profile);
    profile_manager::save_config(&config)
}

#[tauri::command]
fn delete_profile(id: String) -> Result<(), String> {
    let mut config = profile_manager::load_config();
    config.profiles.retain(|p| p.id != id);
    if config.active_profile_id == Some(id) {
        config.active_profile_id = None;
    }
    profile_manager::save_config(&config)
}

#[tauri::command]
async fn start_vpn(
    app_handle: AppHandle,
    state: State<'_, Arc<Mutex<VpnCoreManager>>>,
    profile_id: String,
) -> Result<(), String> {
    let mut config = profile_manager::load_config();
    let profile = config.profiles.iter().find(|p| p.id == profile_id)
        .ok_or_else(|| "Profile not found".to_string())?.clone();
    
    config.active_profile_id = Some(profile_id);
    profile_manager::save_config(&config)?;

    let state_inner = state.inner().clone();
    let mut mgr = state_inner.lock().await;
    mgr.start(app_handle, profile, config.mode, config.dns_server).await
}

#[tauri::command]
async fn stop_vpn(
    app_handle: AppHandle,
    state: State<'_, Arc<Mutex<VpnCoreManager>>>,
) -> Result<(), String> {
    let state_inner = state.inner().clone();
    let mut mgr = state_inner.lock().await;
    mgr.stop().await?;
    let _ = app_handle.emit("vpn-status", mgr.get_status());
    Ok(())
}

#[tauri::command]
async fn get_vpn_status(
    state: State<'_, Arc<Mutex<VpnCoreManager>>>,
) -> Result<VpnStatus, String> {
    let state_inner = state.inner().clone();
    let mgr = state_inner.lock().await;
    Ok(mgr.get_status())
}

#[tauri::command]
async fn ping_server(host: String, port: u16) -> Result<u64, String> {
    use std::time::{Instant, Duration};
    use tokio::net::TcpStream;
    use tokio::time::timeout;

    let start = Instant::now();
    let addr = format!("{}:{}", host, port);
    
    let connect_future = TcpStream::connect(&addr);
    match timeout(Duration::from_secs(3), connect_future).await {
        Ok(Ok(_)) => {
            let duration = start.elapsed().as_millis() as u64;
            Ok(duration)
        }
        Ok(Err(e)) => Err(format!("Connection failed: {}", e)),
        Err(_) => Err("Timeout".to_string()),
    }
}

fn main() {
    let core_manager = Arc::new(Mutex::new(VpnCoreManager::new()));
    let core_manager_clone = core_manager.clone();

    tauri::Builder::default()
        .manage(core_manager)
        .manage(app_update::AppUpdater::default())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            app_update::update_application,
            get_admin_status,
            download_deps,
            get_config,
            save_app_config,
            import_profile_string,
            import_subscription,
            set_active_profile,
            add_profile,
            delete_profile,
            start_vpn,
            stop_vpn,
            get_vpn_status,
            ping_server
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(move |_app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                // Terminate subprocess synchronously on exit
                let mut mgr = core_manager_clone.blocking_lock();
                mgr.terminate_sync();
            }
        });
}
