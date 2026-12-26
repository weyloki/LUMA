//! Самообновление exe на Windows поверх `yamusic_core::update`.

use yamusic_core::update::{http_client, AppInfo, Release};
use base64::Engine as _;
use ring::signature::{UnparsedPublicKey, ECDSA_P256_SHA256_FIXED};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Аргумент, с которым обновлённый exe ждёт, пока закроется старый.
pub const AFTER_UPDATE: &str = "--after-update";

/// Сведения о десктопном пакете для проверки релизов и загрузки обновлений.
pub const APP: AppInfo<'static> = AppInfo {
    name: env!("CARGO_PKG_NAME"),
    version: env!("CARGO_PKG_VERSION"),
    repository: env!("CARGO_PKG_REPOSITORY"),
};

fn old_path(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}

// Формат сообщения совпадает с tools/sign-update.ps1. Подпись привязана к версии и SHA-256.
fn verify_signature(version: &str, sha: &str, signature: &[u8]) -> Result<(), String> {
    let public = base64::engine::general_purpose::STANDARD
        .decode(include_str!("../../tools/update-public.key").trim())
        .map_err(|_| "не читается ключ обновлений")?;
    let message = format!("LUMA-Windows-v1\n{version}\n{sha}");
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, public)
        .verify(message.as_bytes(), signature)
        .map_err(|_| "подпись обновления LUMA не совпала".into())
}

/// Скачиваем потоково. Даже без Content-Length читаем не больше одного лишнего байта.
fn write_verified(input: impl Read, mut output: impl Write, size: u64, sha: &str) -> Result<(), String> {
    let mut input = input.take(size.saturating_add(1));
    let mut digest = Sha256::new();
    let mut buf = vec![0; 64 * 1024];
    let mut written = 0;
    loop {
        let n = input.read(&mut buf).map_err(|e| format!("загрузка: {e}"))?;
        if n == 0 {
            break;
        }
        written += n as u64;
        if written > size {
            return Err("файл больше указанного в релизе".into());
        }
        digest.update(&buf[..n]);
        output.write_all(&buf[..n]).map_err(|e| format!("запись обновления: {e}"))?;
    }
    if written != size {
        return Err("файл скачался не целиком".into());
    }
    if format!("{:x}", digest.finalize()) != sha {
        return Err("контрольная сумма не совпала".into());
    }
    Ok(())
}

/// Существующие файлы рядом с приложением не затираем. При неудачном запуске возвращаем прежний exe.
fn replace(exe: &Path, input: impl Read, size: u64, sha: &str, launch: impl FnOnce(&Path) -> Result<(), String>) -> Result<(), String> {
    let old = old_path(exe);
    if old.try_exists().map_err(|e| e.to_string())? {
        return Err(format!("уже есть резервная копия {}", old.display()));
    }
    let new = exe.with_extension(format!("{}.new.exe", std::process::id()));
    let file = fs::File::create_new(&new).map_err(|e| format!("не удалось создать файл обновления: {e}"))?;
    let verified = write_verified(input, &file, size, sha).and_then(|()| file.sync_all().map_err(|e| e.to_string()));
    drop(file);
    if let Err(e) = verified.and_then(|()| fs::rename(exe, &old).map_err(|e| format!("не удалось заменить exe: {e}"))) {
        let _ = fs::remove_file(&new);
        return Err(e);
    }
    let swapped = fs::rename(&new, exe).map_err(|e| {
        let _ = fs::remove_file(&new);
        format!("не удалось заменить exe: {e}")
    });
    if let Err(e) = swapped.and_then(|()| launch(exe)) {
        fs::rename(&old, exe).map_err(|restore| format!("{e}. Не удалось восстановить {}: {restore}", old.display()))?;
        return Err(e);
    }
    Ok(())
}

/// Скачать, проверить и запустить обновление.
pub fn install(r: &Release) -> Result<(), String> {
    let (url, size, sha) = r.exe.as_ref().ok_or("у релиза нет exe")?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let client = http_client(APP)?;
    let sig = client.get(format!("{url}.sig")).send().map_err(|e| e.without_url().to_string())?;
    if sig.status() != reqwest::StatusCode::OK {
        return Err("нет подписи обновления LUMA".into());
    }
    let mut signature = Vec::new();
    sig.take(65).read_to_end(&mut signature).map_err(|e| e.to_string())?;
    verify_signature(&r.version, sha, &signature)?;
    let response = client
        .get(url)
        .header(reqwest::header::ACCEPT_ENCODING, "identity")
        .timeout(Duration::from_secs(600))
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("загрузка: {}", yamusic_core::config::chain(&e.without_url())))?;
    if response.status() != reqwest::StatusCode::OK || response.content_length().is_some_and(|len| len != *size) {
        return Err("ответ сервера не соответствует файлу релиза".into());
    }
    replace(&exe, response, *size, sha, relaunch)
}

/// Запустить обновлённый exe. Он дождётся, пока этот процесс закроется.
fn relaunch(exe: &Path) -> Result<(), String> {
    std::process::Command::new(exe)
        .arg(AFTER_UPDATE)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("новая версия не запустилась: {e}"))
}

/// Убрать exe прошлой версии, оставшийся после обновления.
pub fn cleanup() {
    let Ok(exe) = std::env::current_exe() else { return };
    let old = old_path(&exe);
    if !old.exists() {
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..10 {
            if std::fs::remove_file(&old).is_ok() || !old.exists() {
                return;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_matches_the_release_tool_and_binds_version_and_digest() {
        let sha = format!("{:x}", Sha256::digest(b"LUMA signature test"));
        let mut signature = base64::engine::general_purpose::STANDARD
            .decode("MYHjxZLFFoXEknbff57wKWwunYU7CN5+F75acNVDqMcdym2lWLRKUKOUwqKMakQhLsP4C3OzoIOy3CQDx4zYqA==")
            .unwrap();
        verify_signature("0.0.0", &sha, &signature).unwrap();
        assert!(verify_signature("1.2.5", &sha, &signature).is_err());
        assert!(verify_signature("0.0.0", &"0".repeat(64), &signature).is_err());
        signature[0] ^= 1;
        assert!(verify_signature("0.0.0", &sha, &signature).is_err());
    }

    #[test]
    fn download_checks_length_and_hash_without_buffering_the_whole_response() {
        let data = vec![37; 150_000];
        let sha = format!("{:x}", Sha256::digest(&data));
        let mut saved = Vec::new();
        write_verified(data.as_slice(), &mut saved, data.len() as u64, &sha).unwrap();
        assert_eq!(saved, data);
        assert!(write_verified(&data[..12], std::io::sink(), 13, &sha).is_err());
        assert!(write_verified(data.as_slice(), std::io::sink(), data.len() as u64, &"0".repeat(64)).is_err());
        let mut stream = std::io::Cursor::new(data);
        assert!(write_verified(&mut stream, std::io::sink(), 25, &sha).is_err());
        assert_eq!(stream.position(), 26);
    }

    #[test]
    fn installation_rolls_back_on_launch_error_and_preserves_existing_files() {
        let dir = std::env::temp_dir().join(format!("luma-update-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let exe = dir.join("player.exe");
        let old = old_path(&exe);
        let new = exe.with_extension(format!("{}.new.exe", std::process::id()));
        let sha = format!("{:x}", Sha256::digest(b"new"));
        fs::write(&exe, b"old").unwrap();
        let bad = replace(&exe, &b"bad"[..], 3, &sha, |_| panic!("непроверенный файл запущен"));
        assert!(bad.is_err() && !new.exists() && !old.exists());
        assert_eq!(fs::read(&exe).unwrap(), b"old");
        let failed = replace(&exe, &b"new"[..], 3, &sha, |path| {
            assert_eq!(fs::read(path).unwrap(), b"new");
            Err("не запустился".into())
        });
        assert_eq!(failed.unwrap_err(), "не запустился");
        assert_eq!(fs::read(&exe).unwrap(), b"old");
        assert!(!new.exists() && !old.exists());
        fs::write(&new, b"other").unwrap();
        assert!(replace(&exe, &b"new"[..], 3, &sha, |_| Ok(())).is_err());
        assert_eq!(fs::read(&new).unwrap(), b"other");
        fs::remove_file(new).unwrap();
        replace(&exe, &b"new"[..], 3, &sha, |_| Ok(())).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"new");
        assert!(replace(&exe, &b"new"[..], 3, &sha, |_| Ok(())).is_err());
        assert_eq!(fs::read(&old).unwrap(), b"old");
        fs::remove_file(exe).unwrap();
        fs::remove_file(old).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn paths() {
        assert_eq!(old_path(Path::new(r"C:\a\yamusic-rs.exe")), Path::new(r"C:\a\yamusic-rs.old.exe"));
        assert_eq!(APP.name, "yamusic-rs");
    }
}
