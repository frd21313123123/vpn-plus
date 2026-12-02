use pelite::pe64::{Pe, PeFile};
use reqwest::{Client, StatusCode};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;
use tauri::{ipc::Channel, AppHandle, State};
use tempfile::NamedTempFile;
use tokio::sync::Mutex;

use crate::core_manager::VpnCoreManager;

const RELEASE_API: &str = "https://api.github.com/repos/frd21313123123/vpn-plus/releases/latest";
const DOWNLOAD_BASE: &str = "https://github.com/frd21313123123/vpn-plus/releases/download";
const ASSET_NAME: &str = "vpn-plus.exe";
const MAX_SIZE: usize = 128 * 1024 * 1024;

#[derive(Default)]
pub struct AppUpdater(Mutex<()>);

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: usize,
    digest: Option<String>,
}

struct Candidate {
    version: Version,
    tag: String,
    size: usize,
    digest: String,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome {
    NoRelease,
    UpToDate,
    DisconnectFirst { version: String },
    Restarting { version: String },
}

#[derive(Clone, Serialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum Progress {
    Downloading { version: String, percent: usize },
    Installing { version: String },
}

fn candidate(release: Release, current: &Version) -> Result<Option<Candidate>, String> {
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let tag = release.tag_name;
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(&tag))
        .map_err(|_| format!("Некорректный номер версии релиза: {tag}"))?;
    if !version.pre.is_empty() || !version.cmp_precedence(current).is_gt() {
        return Ok(None);
    }

    let asset = release
        .assets
        .into_iter()
        .find(|asset| asset.name == ASSET_NAME)
        .ok_or_else(|| format!("В релизе {tag} отсутствует {ASSET_NAME}."))?;
    if !(1..=MAX_SIZE).contains(&asset.size) {
        return Err("Недопустимый размер файла обновления.".into());
    }
    let digest = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|d| d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("GitHub не предоставил SHA-256 файла обновления.")?
        .to_ascii_lowercase();
    Ok(Some(Candidate {
        version,
        tag,
        size: asset.size,
        digest,
    }))
}

fn app_version(bytes: &[u8]) -> Result<Version, String> {
    let invalid = "Файл обновления не является клиентом VPN Plus для Windows x64.";
    let pe = PeFile::from_bytes(bytes).map_err(|_| invalid)?;
    if pe.file_header().Machine != pelite::image::IMAGE_FILE_MACHINE_AMD64 {
        return Err(invalid.into());
    }
    let info = pe
        .resources()
        .map_err(|_| invalid)?
        .version_info()
        .map_err(|_| invalid)?;
    for &language in info.translation() {
        if info.value(language, "ProductName").as_deref() == Some("vpn-plus") {
            if let Some(version) = info.value(language, "ProductVersion") {
                return Version::parse(&version).map_err(|_| invalid.into());
            }
        }
    }
    Err(invalid.into())
}

fn verify(bytes: &[u8], update: &Candidate) -> Result<(), String> {
    if bytes.len() != update.size || format!("{:x}", Sha256::digest(bytes)) != update.digest {
        return Err("Размер или SHA-256 загруженного файла не совпадает с данными релиза.".into());
    }
    if app_version(bytes)? != update.version {
        return Err("Версия внутри EXE отличается от версии релиза.".into());
    }
    Ok(())
}

async fn latest_release(request: reqwest::RequestBuilder) -> Result<Option<Release>, String> {
    let response = request
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| format!("Не удалось связаться с GitHub: {e}"))?;
    match response.status() {
        StatusCode::NOT_FOUND => return Ok(None),
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            return Err("GitHub временно ограничил доступ. Повторите проверку позже.".into());
        }
        _ => {}
    }
    response
        .error_for_status()
        .map_err(|e| format!("Ошибка GitHub: {e}"))?
        .json()
        .await
        .map(Some)
        .map_err(|e| format!("Не удалось прочитать данные релиза: {e}"))
}

async fn download(
    request: reqwest::RequestBuilder,
    update: &Candidate,
    events: &Channel<Progress>,
) -> Result<Vec<u8>, String> {
    let mut response = request
        .timeout(Duration::from_secs(180))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("Не удалось скачать обновление: {e}"))?;
    let mut bytes = Vec::with_capacity(update.size);
    let mut last_percent = None;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("Загрузка прервана: {e}"))?
    {
        if chunk.len() > update.size - bytes.len() {
            return Err("Файл больше указанного в релизе размера.".into());
        }
        bytes.extend_from_slice(&chunk);
        let percent = bytes.len() * 100 / update.size;
        if last_percent != Some(percent) {
            let _ = events.send(Progress::Downloading {
                version: update.version.to_string(),
                percent,
            });
            last_percent = Some(percent);
        }
    }
    verify(&bytes, update)?;
    Ok(bytes)
}

// Windows allows a running image to be renamed. Keep the previous image beside
// the executable and put it back if either the rename or the relaunch fails.
fn replace_and_launch(
    exe: &Path,
    staged: NamedTempFile,
    launch: impl FnOnce(&Path) -> io::Result<()>,
) -> Result<(), String> {
    let backup = exe.with_extension("exe.vpn-plus.previous");
    fs::rename(exe, &backup).map_err(|e| format!("Не удалось сохранить предыдущую версию: {e}"))?;
    let result = staged
        .into_temp_path()
        .persist_noclobber(exe)
        .map_err(|e| e.error)
        .and_then(|()| launch(exe));
    if let Err(error) = result {
        fs::rename(&backup, exe).map_err(|restore| format!(
            "Не удалось установить обновление ({error}) и восстановить EXE ({restore}). Предыдущая версия: {}", backup.display()
        ))?;
        return Err(format!(
            "Установка прервана. Предыдущая версия восстановлена: {error}"
        ));
    }
    Ok(())
}

fn install(exe: &Path, bytes: &[u8], current: &Version) -> Result<(), String> {
    // The OS releases this lock even when an instance crashes. Keep its file
    // in place so overlapping instances always lock the same file.
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(exe.with_extension("exe.vpn-plus.lock"))
        .map_err(|e| format!("Нет доступа к папке приложения: {e}"))?;
    lock.try_lock()
        .map_err(|e| format!("Другой экземпляр занят обновлением: {e}"))?;
    let installed = fs::read(exe).map_err(|e| e.to_string())?;
    if &app_version(&installed)? != current {
        return Err("Файл приложения уже изменился. Перезапустите VPN Plus.".into());
    }
    let mut staged = NamedTempFile::new_in(exe.parent().ok_or("Не найдена папка приложения.")?)
        .map_err(|e| format!("Не удалось создать временный файл рядом с EXE: {e}"))?;
    staged
        .write_all(bytes)
        .and_then(|()| staged.as_file().sync_all())
        .map_err(|e| format!("Не удалось сохранить обновление: {e}"))?;
    replace_and_launch(exe, staged, |path| Command::new(path).spawn().map(|_| ()))
}

#[tauri::command]
pub async fn update_application(
    app: AppHandle,
    updater: State<'_, AppUpdater>,
    core: State<'_, Arc<Mutex<VpnCoreManager>>>,
    on_progress: Channel<Progress>,
    allow_disconnect: bool,
) -> Result<Outcome, String> {
    if !cfg!(all(
        target_os = "windows",
        target_arch = "x86_64",
        not(debug_assertions)
    )) {
        return Err("Обновление доступно в релизной сборке для Windows x64.".into());
    }
    let _operation = updater
        .0
        .try_lock()
        .map_err(|_| "Проверка уже выполняется.")?;
    let current = &app.package_info().version;
    let client = Client::builder()
        .user_agent(format!("vpn-plus/{current}"))
        .https_only(true)
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    let Some(release) = latest_release(client.get(RELEASE_API)).await? else {
        return Ok(Outcome::NoRelease);
    };
    let Some(update) = candidate(release, current)? else {
        return Ok(Outcome::UpToDate);
    };
    let version = update.version.to_string();
    if !allow_disconnect && core.lock().await.is_running() {
        return Ok(Outcome::DisconnectFirst { version });
    }
    // The release tag was parsed as SemVer. Only download from this repository.
    let url = format!("{DOWNLOAD_BASE}/{}/{ASSET_NAME}", update.tag);
    let bytes = download(client.get(url), &update, &on_progress).await?;
    // The user may have connected during download. Serialize the final swap
    // with start_vpn and stop_vpn, without holding the VPN lock during I/O to GitHub.
    let mut manager = core.lock().await;
    if manager.is_running() && !allow_disconnect {
        return Ok(Outcome::DisconnectFirst { version });
    }
    let _ = on_progress.send(Progress::Installing {
        version: version.clone(),
    });
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let current = current.clone();
    tauri::async_runtime::spawn_blocking(move || install(&exe, &bytes, &current))
        .await
        .map_err(|e| e.to_string())??;
    // Keep an active tunnel until the verified replacement actually starts.
    if manager.is_running() {
        let _ = manager.stop().await;
    }
    app.exit(0);
    Ok(Outcome::Restarting { version })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn release(tag: &str) -> Release {
        Release {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
            assets: vec![Asset {
                name: ASSET_NAME.into(),
                size: 3,
                digest: Some(format!("sha256:{:x}", Sha256::digest(b"abc"))),
            }],
        }
    }

    #[test]
    fn compares_stable_versions_numerically() {
        let current = Version::new(0, 2, 0);
        for tag in ["v0.10.0", "0.2.1"] {
            assert!(candidate(release(tag), &current).unwrap().is_some());
        }
        for tag in ["v0.1.9", "v0.2.0", "v0.2.0+build", "v1.0.0-beta.1"] {
            assert!(candidate(release(tag), &current).unwrap().is_none());
        }
        let mut hidden = release("v1.0.0");
        hidden.draft = true;
        assert!(candidate(hidden, &current).unwrap().is_none());
        let mut preview = release("v1.0.0");
        preview.prerelease = true;
        assert!(candidate(preview, &current).unwrap().is_none());
        assert!(candidate(release("v1/other"), &current).is_err());
    }

    #[test]
    fn requires_the_portable_asset_with_a_digest_and_bounded_size() {
        let current = Version::new(0, 1, 0);
        for (name, digest, size) in [
            ("setup.exe", Some(format!("sha256:{}", "a".repeat(64))), 3),
            (ASSET_NAME, None, 3),
            (ASSET_NAME, Some("sha256:00".into()), 3),
            (
                ASSET_NAME,
                Some(format!("sha256:{}", "a".repeat(64))),
                MAX_SIZE + 1,
            ),
        ] {
            let mut r = release("v0.2.0");
            r.assets = vec![Asset {
                name: name.into(),
                size,
                digest,
            }];
            assert!(candidate(r, &current).is_err());
        }
    }

    #[test]
    fn rejects_truncated_modified_and_non_executable_assets() {
        let update = candidate(release("v0.2.0"), &Version::new(0, 1, 0))
            .unwrap()
            .unwrap();
        assert!(verify(b"ab", &update).unwrap_err().contains("SHA-256"));
        assert!(verify(b"bad", &update).unwrap_err().contains("SHA-256"));
        assert!(verify(b"abc", &update).unwrap_err().contains("Windows x64"));
    }

    #[test]
    fn replaces_portable_file_and_restores_it_if_relaunch_fails() {
        let dir = tempdir().unwrap();
        let exe = dir.path().join("Мой VPN.exe");
        fs::write(&exe, b"old").unwrap();
        for success in [false, true] {
            let mut staged = NamedTempFile::new_in(dir.path()).unwrap();
            staged.write_all(b"new").unwrap();
            let result = replace_and_launch(&exe, staged, |path| {
                assert_eq!(fs::read(path)?, b"new");
                if success {
                    Ok(())
                } else {
                    Err(io::Error::other("launch failed"))
                }
            });
            assert_eq!(result.is_ok(), success);
            assert_eq!(
                fs::read(&exe).unwrap(),
                if success { b"new" } else { b"old" }
            );
        }
        assert_eq!(
            fs::read(exe.with_extension("exe.vpn-plus.previous")).unwrap(),
            b"old"
        );
    }
    #[cfg(windows)]
    #[test]
    fn swaps_a_running_windows_image_and_starts_the_replacement() {
        use std::process::Stdio;

        let dir = tempdir().unwrap();
        let shell = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap())
            .join("System32/cmd.exe");
        let exe = dir.path().join("VPN Plus.exe");
        fs::copy(&shell, &exe).unwrap();
        let mut old = Command::new(&exe)
            .args(["/d", "/q"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut staged = NamedTempFile::new_in(dir.path()).unwrap();
        io::copy(&mut fs::File::open(shell).unwrap(), &mut staged).unwrap();
        let result = replace_and_launch(&exe, staged, |path| {
            let status = Command::new(path)
                .args(["/d", "/c", "exit", "0"])
                .status()?;
            if status.success() {
                Ok(())
            } else {
                Err(io::Error::other("replacement failed"))
            }
        });
        drop(old.stdin.take());
        old.wait().unwrap();
        result.unwrap();
    }

    async fn serve(status: &'static str, body: Vec<u8>) -> reqwest::RequestBuilder {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            socket.read(&mut [0; 4096]).await.unwrap();
            let headers = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            socket.write_all(headers.as_bytes()).await.unwrap();
            socket.write_all(&body).await.unwrap();
        });
        Client::builder()
            .no_proxy()
            .build()
            .unwrap()
            .get(format!("http://{addr}/"))
    }

    #[tokio::test]
    async fn distinguishes_no_release_from_network_and_metadata_errors() {
        assert!(latest_release(serve("404 Not Found", vec![]).await)
            .await
            .unwrap()
            .is_none());
        assert!(latest_release(serve("429 Too Many Requests", vec![]).await)
            .await
            .is_err());
        assert!(
            latest_release(serve("200 OK", b"broken json".to_vec()).await)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    #[ignore = "requires a packaged client in VPN_PLUS_TEST_EXE"]
    async fn downloads_and_verifies_a_packaged_client_from_a_test_release() {
        let bytes = fs::read(std::env::var_os("VPN_PLUS_TEST_EXE").unwrap()).unwrap();
        let version = std::env::var("VPN_PLUS_TEST_VERSION").unwrap();
        let metadata = serde_json::json!({
            "tag_name": format!("v{version}"), "draft": false, "prerelease": false,
            "assets": [{ "name": ASSET_NAME, "size": bytes.len(),
                "digest": format!("sha256:{:x}", Sha256::digest(&bytes)) }]
        });
        let release = latest_release(serve("200 OK", metadata.to_string().into_bytes()).await)
            .await
            .unwrap()
            .unwrap();
        let mut update = candidate(release, &Version::parse("0.0.0-0").unwrap())
            .unwrap()
            .unwrap();
        let downloaded = download(
            serve("200 OK", bytes).await,
            &update,
            &Channel::new(|_| Ok(())),
        )
        .await
        .unwrap();
        update.version.patch += 1;
        assert!(verify(&downloaded, &update).is_err());
    }
}
