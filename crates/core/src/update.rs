//! Проверка обновлений через релизы GitHub, общая для десктопа и Android.

use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Как часто спрашивать GitHub. У оригинала UPDATE_POLL_INTERVAL_MS — те же 30 минут.
pub const POLL: Duration = Duration::from_secs(30 * 60);

/// До какого времени (секунды Unix) GitHub просил больше не спрашивать (#128).
static RETRY_AT: AtomicU64 = AtomicU64::new(0);

/// Проверка включена в настройках («Проверять обновления»).
pub static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Сведения о приложении для запросов к GitHub Releases.
#[derive(Clone, Copy)]
pub struct AppInfo<'a> {
    pub name: &'a str,
    pub version: &'a str,
    pub repository: &'a str,
}

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    /// Страница релиза на GitHub (или ссылка на APK для Android).
    pub page: String,
    /// EXE с отдельной подписью .sig в том же релизе. Нет — обновить можно только вручную.
    pub exe: Option<(String, u64, String)>,
}

const MAX_METADATA: u64 = 2 << 20;
const MAX_EXE: u64 = 256 << 20;

fn asset_redirect(from: &reqwest::Url, to: &reqwest::Url) -> bool {
    // У API редиректов нет. Только ссылка на файл с github.com ведёт в хранилище релизов.
    from.host_str() == Some("github.com")
        && to.scheme() == "https"
        && to.host_str() == Some("release-assets.githubusercontent.com")
        && to.port().is_none()
        && to.username().is_empty()
        && to.password().is_none()
}

/// HTTP-клиент с обязательным для GitHub API заголовком User-Agent.
pub fn http_client(app: AppInfo<'_>) -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent(format!("{}/{}", app.name, app.version))
        .https_only(true)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if matches!(attempt.previous(), [from] if asset_redirect(from, attempt.url())) {
                attempt.follow()
            } else {
                attempt.error("недопустимое перенаправление GitHub")
            }
        }))
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())
}

/// «v1.2.3» / «1.2.3» → (1, 2, 3). Пре-релизы (`/releases/latest` их и так не отдаёт) не нужны.
fn parse_version(s: &str) -> Option<(u32, u32, u32)> {
    let s = s.strip_prefix('v').unwrap_or(s);
    if !s.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let mut parts = s.split('.');
    let version = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next().unwrap_or("0").parse().ok()?);
    parts.next().is_none().then_some(version)
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Отказ из-за лимита запросов: когда спросить снова. Как велит документация GitHub
/// («Exceeding the rate limit»): через `Retry-After` секунд, а при `X-RateLimit-Remaining: 0` —
/// в `X-RateLimit-Reset`, и не раньше чем через минуту. None — отказ по другой причине.
fn retry_at(headers: &reqwest::header::HeaderMap, now: u64) -> Option<u64> {
    let num = |name: &str| headers.get(name)?.to_str().ok()?.trim().parse::<u64>().ok();
    let at = match num("retry-after") {
        Some(secs) => now.saturating_add(secs),
        None if num("x-ratelimit-remaining") == Some(0) => num("x-ratelimit-reset")?,
        None => return None,
    };
    Some(at.max(now + 60))
}

/// «GitHub ограничил запросы до 15:12» — по местному времени.
fn limited(at: u64) -> String {
    let time = chrono::DateTime::from_timestamp(at as i64, 0)
        .map(|t| t.with_timezone(&chrono::Local).format("%H:%M").to_string())
        .unwrap_or_default();
    format!("GitHub ограничил запросы до {time}")
}

/// Когда проверять снова: через полчаса, а после отказа по лимиту — не раньше, чем разрешил GitHub.
pub fn next_check() -> Duration {
    POLL.max(Duration::from_secs(RETRY_AT.load(Ordering::Relaxed).saturating_sub(unix_now())))
}

/// Последний релиз, если он новее запущенной версии.
pub fn check(app: AppInfo<'_>) -> Result<Option<Release>, String> {
    // Пока лимит не сброшен, GitHub всё равно ответит 403: запрос не тратим.
    let at = RETRY_AT.load(Ordering::Relaxed);
    if at > unix_now() {
        return Err(limited(at));
    }
    let api = app.repository.replace("https://github.com/", "https://api.github.com/repos/");
    let resp = http_client(app)?.get(format!("{api}/releases/latest")).send().map_err(|e| crate::config::chain(&e))?;
    // 404 — релизов ещё нет.
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !resp.status().is_success() {
        if let Some(at) = retry_at(resp.headers(), unix_now()) {
            RETRY_AT.store(at, Ordering::Relaxed);
            return Err(format!("{} (HTTP {})", limited(at), resp.status().as_u16()));
        }
        return Err(format!("GitHub: HTTP {}", resp.status()));
    }
    let mut body = Vec::new();
    resp.take(MAX_METADATA + 1).read_to_end(&mut body).map_err(|e| e.to_string())?;
    if body.len() as u64 > MAX_METADATA {
        return Err("слишком большой ответ GitHub".into());
    }
    let v = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    parse_release(app, &v)
}

fn asset_url(app: AppInfo<'_>, tag: &str, asset: &serde_json::Value) -> Option<String> {
    let name = asset.get("name")?.as_str()?;
    let expected = format!("{}/releases/download/{tag}/{name}", app.repository);
    (asset.get("browser_download_url")?.as_str()? == expected).then_some(expected)
}

fn exe_asset(app: AppInfo<'_>, tag: &str, asset: &serde_json::Value) -> Option<(String, u64, String)> {
    let url = asset_url(app, tag, asset)?;
    let size = asset.get("size")?.as_u64()?;
    let sha = asset.get("digest")?.as_str()?.strip_prefix("sha256:")?;
    if !(1..=MAX_EXE).contains(&size) || sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some((url, size, sha.to_ascii_lowercase()))
}

fn parse_release(app: AppInfo<'_>, v: &serde_json::Value) -> Result<Option<Release>, String> {
    if v["draft"] == true || v["prerelease"] == true {
        return Ok(None);
    }
    let tag = v.get("tag_name").and_then(|t| t.as_str()).ok_or("в релизе нет версии")?;
    let (Some(latest), Some(current)) = (parse_version(tag), parse_version(app.version)) else {
        return Err("непонятная версия релиза".into());
    };
    if latest <= current {
        return Ok(None);
    }
    let legacy_exe = format!("{}.exe", app.name);
    let apk_asset = format!("{}-arm64-v8a.apk", app.name);
    // На Linux exe не нужен: новый пакет ставится со страницы релиза.
    let assets = v.get("assets").and_then(|a| a.as_array()).filter(|_| cfg!(windows));
    let exe = assets.and_then(|assets| {
        let find = |name: &str| assets.iter().find(|a| a.get("name").and_then(|n| n.as_str()) == Some(name));
        let a = find("LUMA-Liquid.exe").or_else(|| find(&legacy_exe))?;
        let exe = exe_asset(app, tag, a)?;
        let signature = find(&format!("{}.sig", a["name"].as_str()?))?;
        (signature["size"].as_u64() == Some(64) && asset_url(app, tag, signature)? == format!("{}.sig", exe.0)).then_some(exe)
    });
    let apk = v
        .get("assets")
        .and_then(|a| a.as_array())
        .filter(|_| cfg!(target_os = "android"))
        .and_then(|assets| assets.iter().find(|a| a.get("name").and_then(|n| n.as_str()) == Some(apk_asset.as_str())))
        .and_then(|a| asset_url(app, tag, a));
    Ok(Some(Release {
        version: tag.strip_prefix('v').unwrap_or(tag).to_string(),
        page: apk.unwrap_or_else(|| format!("{}/releases/tag/{tag}", app.repository)),
        exe,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luma_update() {
        let app = AppInfo { name: "yamusic-rs", version: "1.2.3", repository: "https://github.com/weyloki/LUMA" };
        let url = "https://github.com/weyloki/LUMA/releases/download/v1.2.4/LUMA-Liquid.exe";
        let mut release = serde_json::json!({
            "tag_name": "v1.2.4",
            "html_url": "https://example.org/release",
            "assets": [{"name": "LUMA-Liquid.exe", "browser_download_url": url,
                        "size": 123, "digest": format!("sha256:{}", "a".repeat(64))},
                       {"name": "LUMA-Liquid.exe.sig", "browser_download_url": format!("{url}.sig"), "size": 64}]
        });
        let update = parse_release(app, &release).unwrap().unwrap();
        assert_eq!(update.version, "1.2.4");
        assert_eq!(update.page, "https://github.com/weyloki/LUMA/releases/tag/v1.2.4");
        if cfg!(windows) {
            assert_eq!(update.exe.unwrap(), (url.into(), 123, "a".repeat(64)));
        }
        let mut unsigned = release.clone();
        unsigned["assets"].as_array_mut().unwrap().pop();
        assert!(parse_release(app, &unsigned).unwrap().unwrap().exe.is_none());
        for field in ["draft", "prerelease"] {
            release[field] = true.into();
            assert!(parse_release(app, &release).unwrap().is_none());
            release[field] = false.into();
        }
        release["tag_name"] = "1.2.4".into();
        let update = parse_release(app, &release).unwrap().unwrap();
        assert!(update.page.ends_with("/tag/1.2.4"));
        assert!(update.exe.is_none());
        for tag in ["v1.2.3", "v1.2.2"] {
            release["tag_name"] = tag.into();
            assert!(parse_release(app, &release).unwrap().is_none());
        }
    }

    #[test]
    fn exe_requires_matching_repository_tag_name_size_and_sha256() {
        let app = AppInfo { name: "yamusic-rs", version: "1.2.3", repository: "https://github.com/weyloki/LUMA" };
        let url = "https://github.com/weyloki/LUMA/releases/download/v1.2.4/LUMA-Liquid.exe";
        let valid = serde_json::json!({
            "name": "LUMA-Liquid.exe", "browser_download_url": url,
            "size": 123, "digest": format!("sha256:{}", "A".repeat(64))
        });
        assert_eq!(exe_asset(app, "v1.2.4", &valid), Some((url.into(), 123, "a".repeat(64))));
        for (field, value) in [
            ("browser_download_url", url.replace("github.com", "example.org").into()),
            ("browser_download_url", url.replace("weyloki", "elsewhere").into()),
            ("browser_download_url", url.replace("v1.2.4", "v1.2.3").into()),
            ("browser_download_url", url.replace("LUMA-Liquid", "other").into()),
            ("size", 0.into()),
            ("size", (MAX_EXE + 1).into()),
            ("digest", "sha256:abcd".into()),
            ("digest", format!("sha256:{}", "g".repeat(64)).into()),
        ] {
            let mut asset = valid.clone();
            asset[field] = value;
            assert!(exe_asset(app, "v1.2.4", &asset).is_none());
        }
    }

    #[test]
    fn only_the_release_download_can_redirect_to_github_storage() {
        let download = reqwest::Url::parse("https://github.com/weyloki/LUMA/releases/download/v1.2.4/LUMA-Liquid.exe").unwrap();
        let api = reqwest::Url::parse("https://api.github.com/repos/weyloki/LUMA/releases/latest").unwrap();
        let cdn = reqwest::Url::parse("https://release-assets.githubusercontent.com/asset?sig=test").unwrap();
        assert!(asset_redirect(&download, &cdn));
        assert!(!asset_redirect(&api, &cdn));
        for url in [
            "http://release-assets.githubusercontent.com/a",
            "https://release-assets.githubusercontent.com.example.org/a",
            "https://user@release-assets.githubusercontent.com/a",
            "https://release-assets.githubusercontent.com:8443/a",
        ] {
            assert!(!asset_redirect(&download, &reqwest::Url::parse(url).unwrap()));
        }
    }

    #[test]
    fn versions() {
        assert_eq!(parse_version("v0.2.0"), Some((0, 2, 0)));
        assert_eq!(parse_version("1.10"), Some((1, 10, 0)));
        assert!(parse_version("v0.10.0") > parse_version("0.9.9"));
        for tag in ["latest", "v1.2.4-rc1", "v1.2.4.5", "vv1.2.4", "1.2.3/path", "1.2.3?x", "1.2.+3"] {
            assert_eq!(parse_version(tag), None);
        }
    }

    #[test]
    fn rate_limit() {
        let headers = |pairs: &[(&'static str, &str)]| {
            let mut h = reqwest::header::HeaderMap::new();
            for (name, value) in pairs {
                h.insert(*name, value.parse().unwrap());
            }
            h
        };
        assert_eq!(retry_at(&headers(&[("retry-after", "120")]), 1000), Some(1120));
        assert_eq!(retry_at(&headers(&[("x-ratelimit-remaining", "0"), ("x-ratelimit-reset", "4600")]), 1000), Some(4600));
        // Сброс по часам GitHub уже прошёл — всё равно ждём минуту.
        assert_eq!(retry_at(&headers(&[("x-ratelimit-remaining", "0"), ("x-ratelimit-reset", "900")]), 1000), Some(1060));
        // 403 не из-за лимита.
        assert_eq!(retry_at(&headers(&[("x-ratelimit-remaining", "41"), ("x-ratelimit-reset", "4600")]), 1000), None);
        assert_eq!(retry_at(&headers(&[]), 1000), None);
    }
}
