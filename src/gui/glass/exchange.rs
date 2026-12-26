use super::Style;
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{ImageFormat, ImageReader};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Cursor, Read, Write},
    path::Path,
};

const MAX_IMAGE: usize = 32 << 20;
const MAX_STYLE: usize = 65536;
const MAX_JSON: usize = MAX_STYLE + MAX_IMAGE.div_ceil(3) * 4;
const BAD_THEME: &str = "Некорректный файл или версия темы";
const BAD_IMAGE: &str = "Проверьте файл фона. Максимальный размер — 32 МиБ";

#[derive(Serialize, Deserialize)]
struct ThemeFile {
    #[serde(flatten)]
    style: Style,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wallpaper_base64: Option<String>,
}

fn read_limited(path: &str, limit: usize) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    File::open(path)?
        .take(limit as u64 + 1)
        .read_to_end(&mut data)?;
    if data.len() > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(data)
}

fn check_image(bytes: &[u8]) -> Result<&'static str, &'static str> {
    if bytes.len() > MAX_IMAGE {
        return Err(BAD_IMAGE);
    }
    let format = image::guess_format(bytes).map_err(|_| BAD_IMAGE)?;
    let ext = match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::WebP => "webp",
        ImageFormat::Gif => "gif",
        _ => return Err(BAD_IMAGE),
    };
    // Check the first frame with the same allocation limit as the player.
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(128 << 20);
    reader.limits(limits);
    reader.decode().map_err(|_| BAD_IMAGE)?;
    Ok(ext)
}

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create_new(path)?;
    if let Err(err) = file.write_all(bytes) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(err);
    }
    Ok(())
}

pub(super) fn export(file: &str, current: &Style) -> Result<&'static str, &'static str> {
    let mut style = current.clone();
    let path = std::mem::take(&mut style.photo);
    let wallpaper_base64 = if style.live[0] == 0 && !path.is_empty() {
        let bytes = read_limited(&path, MAX_IMAGE).map_err(|_| BAD_IMAGE)?;
        check_image(&bytes)?;
        Some(STANDARD.encode(bytes))
    } else {
        None
    };
    let theme = ThemeFile {
        style,
        wallpaper_base64,
    };
    let json = serde_json::to_vec_pretty(&theme).map_err(|_| BAD_THEME)?;
    write_new(Path::new(file), &json).map_err(|_| "Укажите новый доступный файл .json")?;
    Ok("Тема экспортирована")
}

pub(super) fn import(file: &str, previous: &str, dir: &Path) -> Result<Style, &'static str> {
    let json = read_limited(file, MAX_JSON).map_err(|_| BAD_THEME)?;
    let ThemeFile {
        mut style,
        wallpaper_base64,
    } = serde_json::from_slice(&json).map_err(|_| BAD_THEME)?;
    let size = json.len() - wallpaper_base64.as_ref().map_or(0, String::len);
    drop(json);
    // Never open a path supplied by a theme. Legacy files keep the user's wallpaper.
    style.photo = previous.to_owned();
    if size > MAX_STYLE || !style.valid() {
        return Err(BAD_THEME);
    }
    if let Some(encoded) = wallpaper_base64 {
        let bytes = STANDARD.decode(encoded).map_err(|_| BAD_IMAGE)?;
        let ext = check_image(&bytes)?;
        let path = dir.join(format!("{:x}.{ext}", Sha256::digest(&bytes)));
        let save_error = "Не удалось сохранить фон темы";
        style.photo = path.to_str().ok_or(save_error)?.to_owned();
        if !style.valid() {
            return Err(save_error);
        }
        fs::create_dir_all(dir).map_err(|_| save_error)?;
        match write_new(&path, &bytes) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                if read_limited(&style.photo, MAX_IMAGE).map_err(|_| save_error)? != bytes {
                    return Err(save_error);
                }
            }
            Err(_) => return Err(save_error),
        }
    }
    Ok(style)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_theme_survives_removing_the_original() {
        let dir = std::env::temp_dir().join(format!("luma-share-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for (ext, format) in [("png", ImageFormat::Png), ("gif", ImageFormat::Gif)] {
            let source = dir.join(format!("private.{ext}"));
            image::DynamicImage::new_rgba8(16, 12)
                .save_with_format(&source, format)
                .unwrap();
            let bytes = fs::read(&source).unwrap();
            let mut style = Style::preset(3);
            style.photo = source.to_str().unwrap().into();
            let file = dir.join(format!("{ext}.json"));
            let path = file.to_str().unwrap();
            export(path, &style).unwrap();
            assert!(export(path, &style).is_err());
            assert!(!fs::read_to_string(path).unwrap().contains("private"));
            fs::remove_file(source).unwrap();
            let imported = import(path, "old.png", &dir).unwrap();
            assert_eq!(imported.colors, style.colors);
            assert_eq!(imported.levels, style.levels);
            assert_eq!(fs::read(&imported.photo).unwrap(), bytes);
            assert_eq!(import(path, "", &dir).unwrap().photo, imported.photo);
            fs::remove_file(imported.photo).unwrap();
            fs::remove_file(file).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn ignores_external_paths_and_rejects_invalid_images() {
        let file = std::env::temp_dir().join(format!("luma-legacy-{}.json", std::process::id()));
        let path = file.to_str().unwrap();
        let mut style = Style {
            photo: "private.gif".into(),
            ..Style::default()
        };
        fs::write(path, serde_json::to_vec(&style).unwrap()).unwrap();
        assert_eq!(import(path, "mine.png", &file).unwrap().photo, "mine.png");
        let mut json = serde_json::to_value(&style).unwrap();
        json["wallpaper_base64"] = STANDARD.encode(b"broken").into();
        fs::write(path, json.to_string()).unwrap();
        assert!(import(path, "", &file).is_err());
        fs::remove_file(path).unwrap();
        style.live[0] = 1;
        export(path, &style).unwrap();
        assert!(!fs::read_to_string(path).unwrap().contains("private"));
        assert_eq!(import(path, "", &file).unwrap().live, style.live);
        fs::remove_file(file).unwrap();
    }
}
