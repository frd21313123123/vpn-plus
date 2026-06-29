use std::path::{Path, PathBuf};
use std::fs;
use std::io::{self, Cursor};
use is_elevated::is_elevated;
use tauri::Manager;

pub fn is_admin() -> bool {
    is_elevated()
}

pub fn get_app_dir() -> PathBuf {
    let app_data = std::env::var("APPDATA").expect("Failed to get APPDATA environment variable");
    let path = PathBuf::from(app_data).join("vpn-plus");
    if !path.exists() {
        fs::create_dir_all(&path).ok();
    }
    path
}

pub fn get_singbox_path() -> PathBuf {
    get_app_dir().join("sing-box.exe")
}

pub fn get_wintun_path() -> PathBuf {
    get_app_dir().join("wintun.dll")
}

pub async fn check_and_download_dependencies<F>(app_handle: &tauri::AppHandle, on_progress: F) -> Result<(), String> 
where
    F: Fn(String) + Send + Sync + 'static
{
    let app_dir = get_app_dir();
    let singbox_path = get_singbox_path();
    let wintun_path = get_wintun_path();

    // 1. Try to copy from local application resources (offline-capable)
    if !singbox_path.exists() || !wintun_path.exists() {
        on_progress("Extracting local core components...".to_string());
        if let Ok(resource_dir) = app_handle.path().resource_dir() {
            let local_singbox = resource_dir.join("resources").join("sing-box.exe");
            let local_wintun = resource_dir.join("resources").join("wintun.dll");

            if local_singbox.exists() && !singbox_path.exists() {
                if let Ok(metadata) = fs::metadata(&local_singbox) {
                    if metadata.len() > 10240 { // Only copy if larger than 10KB (not placeholder)
                        if let Err(e) = fs::copy(&local_singbox, &singbox_path) {
                            on_progress(format!("Extraction warning (sing-box): {}", e));
                        } else {
                            on_progress("Extracted sing-box core successfully.".to_string());
                        }
                    }
                }
            }

            if local_wintun.exists() && !wintun_path.exists() {
                if let Ok(metadata) = fs::metadata(&local_wintun) {
                    if metadata.len() > 10240 { // Only copy if larger than 10KB (not placeholder)
                        if let Err(e) = fs::copy(&local_wintun, &wintun_path) {
                            on_progress(format!("Extraction warning (WinTun): {}", e));
                        } else {
                            on_progress("Extracted WinTun driver successfully.".to_string());
                        }
                    }
                }
            }
        }
    }

    // 2. Fallback to web download if files are still missing
    if !singbox_path.exists() {
        on_progress("Downloading sing-box core from web...".to_string());
        download_singbox(&app_dir).await.map_err(|e| format!("Failed to download sing-box: {}", e))?;
        on_progress("sing-box core downloaded successfully.".to_string());
    }

    if !wintun_path.exists() {
        on_progress("Downloading WinTun driver from web...".to_string());
        download_wintun(&app_dir).await.map_err(|e| format!("Failed to download WinTun: {}", e))?;
        on_progress("WinTun driver downloaded successfully.".to_string());
    }

    Ok(())
}

async fn download_singbox(dest_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let url = "https://github.com/SagerNet/sing-box/releases/download/v1.9.3/sing-box-1.9.3-windows-amd64.zip";
    let bytes = download_bytes(url).await?;
    
    let reader = Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader)?;
    
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let name = file.name().replace("\\", "/");
        if name.ends_with("sing-box.exe") {
            let dest_path = dest_dir.join("sing-box.exe");
            let mut outfile = fs::File::create(&dest_path)?;
            io::copy(&mut file, &mut outfile)?;
            return Ok(());
        }
    }
    
    Err("sing-box.exe not found in zip archive".into())
}

async fn download_wintun(dest_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let url = "https://www.wintun.net/builds/wintun-0.14.1.zip";
    let bytes = download_bytes(url).await?;
    
    let reader = Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader)?;
    
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let name = file.name().replace("\\", "/");
        if name.ends_with("wintun/bin/amd64/wintun.dll") || name.ends_with("bin/amd64/wintun.dll") {
            let dest_path = dest_dir.join("wintun.dll");
            let mut outfile = fs::File::create(&dest_path)?;
            io::copy(&mut file, &mut outfile)?;
            return Ok(());
        }
    }
    
    Err("wintun.dll not found in zip archive".into())
}

async fn download_bytes(url: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .build()?;
    let response = client.get(url).send().await?;
    if !response.status().is_success() {
        return Err(format!("HTTP error: {}", response.status()).into());
    }
    let bytes = response.bytes().await?;
    Ok(bytes.to_vec())
}
