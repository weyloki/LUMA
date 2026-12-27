<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="icons/luma-dark.svg">
    <img src="icons/luma-light.svg" width="228" alt="LUMA">
  </picture>

**An unofficial Yandex Music player for Windows 10 and 11 (x64)**

Listen to My Wave and your playlists. Customize colors, wallpaper and panel opacity in the Liquid Glass editor.

[![Download LUMA for Windows x64](docs/download.svg)](https://github.com/weyloki/LUMA/releases/latest/download/LUMA-Liquid.exe)

[Releases](https://github.com/weyloki/LUMA/releases) · [Verify the EXE](#verify-the-exe) · [FAQ](#faq) · [Report a bug](https://github.com/weyloki/LUMA/issues/new/choose) · [Русский](README.md)

</div>

![LUMA showing the “Идеальный бит” playlist with Play, Trailer and Pin controls next to the cover](docs/screenshots/playlist.jpg)

## First launch

1. Download [**LUMA-Liquid.exe**](https://github.com/weyloki/LUMA/releases/latest/download/LUMA-Liquid.exe) and run it from a folder you can write to. There’s no installer.
2. Open [ya.ru/device](https://ya.ru/device) on your computer or phone. Sign in to Yandex, enter the code shown in LUMA and confirm. Full tracks require Yandex Plus.
3. Open **Radio** to start **My Wave**, or use **Search** to find a track, album or playlist.

Try searching for **Идеальный бит**, the playlist pictured above. Click **Trailer** to preview short clips or **Play** to start the playlist. Click the pin to keep it in your sidebar. Click the heart next to a track to add it to your favorites.

## New in LUMA 1.2.6

**Smooth mode** uses the GPU when available. Blurred GIFs take up less cache space and need less repeated decoding. In full screen, LUMA skips drawing the page behind the player. Animation settings take effect immediately. LUMA selects the renderer at startup. If you encounter graphics driver issues, quit LUMA from the tray and run `LUMA-Liquid.exe --software`.

Open **My statistics** in **Collection**, or under albums and playlists in Classic. Choose the current week starting on Monday, month or year. Select a top track to play it or an artist to open their page.

LUMA counts audio played locally, excluding pauses, jumps and trailers. Each start counts once after 30 seconds or half of a shorter track. Earlier listening hours are not inferred from Yandex history. Each account has a local `listens-….json` file with track metadata, daily listening times and play counts. Use **Clear journal** and confirm to erase it.

- **Smart playlists** include up to 50 most played liked tracks in the past 30 days, liked tracks last heard at least 30 days ago and tracks first counted by LUMA in the last 14 days. The player checks availability through the Yandex Music catalog.
- In **My Wave** settings, enable **Do not repeat today**. If recommendations run out, allow repeats or try again.
- Choose **Save as playlist** in the queue. Start at the current track or save the entire loaded queue. Removing duplicates is optional. Keep the dialog open to resume after a failed batch.
- In **Settings → Sound and playback**, set the sleep timer to the end of the current track. Choose a fade of 0, 5, 15 or 30 seconds.
- On Windows, assign global shortcuts in **Settings → Hotkeys** with Ctrl or Alt and a letter or digit. Shift is optional.
- Select waves, particles or a gradient under **Appearance → Background**. Switch back to **File** to restore your image. Choose vinyl in the full-screen player. The record scales with the window. The glow matches the cover and responds to bass, while the tonearm follows playback. Light mode and disabled animations keep effects still.

## Appearance and audio

| Settings → Appearance | Player bar → sliders icon |
| :--- | :--- |
| ![Liquid Glass editor with the color wheel, brightness and opacity controls](docs/screenshots/colors.png) | ![Sound settings with three quality levels and an equalizer switch](docs/screenshots/sound.jpg) |
| Under **Темы** (Themes), try **Pearl Glass** for a light theme or **Midnight Glass** for a dark one. Open **Эффекты** (Effects) to adjust panel transparency and text size. | Choose the lowest setting on a slow connection. The highest setting supports lossless playback when available. The switch below the quality options turns on the equalizer. |

Open **Фон** (Background) to choose a GIF, PNG, JPEG or WebP and adjust blur and dimming. Keep the file in place so LUMA can load it at startup. GIFs pause in light performance mode and when animations are off.

Under **Цвета** (Colors), select an element and drag the marker around the color wheel. Adjust brightness and opacity with the sliders. Open **Точная настройка цвета** for HEX, RGB or HSV. Click **Применить** (Apply) to keep your changes.

<details>
<summary><b>Save and share a theme</b></summary>

Under **Темы → Мои темы** (My themes), name your theme, click **Сохранить тему** (Save theme), then **Применить** (Apply). To share it, click **Экспорт…** and choose a new `.json` file. LUMA embeds the selected image or GIF (up to 32 MiB) without its local path. For waves, particles or gradients, LUMA shares the effect settings and leaves out any hidden image.

On another PC, click **Импорт…** and select the JSON file. LUMA saves the embedded wallpaper in its data folder. Themes without an embedded image keep your existing wallpaper file. Click **Применить** (Apply) to keep the changes or **Отменить** (Cancel) to undo the preview.

</details>

To turn off animations, choose the lighter performance mode in **Settings**.

## Controls

In **Settings → Sound and playback**, toggle the spectrum on the cover or set a sleep timer for 15, 30, 45, 60 or 90 minutes. The timer pauses playback. You can cancel it beside the countdown.

After a crash, LUMA tries to restore the queue and position on pause. This requires a connection and the same account. **Clear cache** removes cached icons and fonts from disk and clears in-memory covers. Downloads and themes are preserved.

On the right side of the player bar, click **Queue** to see what’s next. The **Lyrics** button beside it opens the lyrics in full screen when available.

| Default keys | Action |
| :--- | :--- |
| <kbd>K</kbd> · <kbd>M</kbd> | Play or pause · mute or unmute |
| <kbd>P</kbd> · <kbd>N</kbd> | Previous · next track |
| <kbd>←</kbd> · <kbd>→</kbd> | Seek back · forward two seconds |
| <kbd>↑</kbd> · <kbd>↓</kbd> | Volume up · down |
| <kbd>W</kbd> | Toggle the full-screen player |

Shortcuts work when LUMA has focus and you’re outside a text field. For a smaller window, click the mini-player icon next to the minimize button.

<details>
<summary><b>All shortcuts and how to change them</b></summary>

Open **Settings → Keyboard shortcuts**, click the key next to an action and press its replacement.

![Keyboard shortcuts for playback, volume, reactions, repeat and shuffle](docs/screenshots/shortcuts.jpg)

</details>

## Updates

Starting with **1.2.3**, LUMA checks [GitHub Releases](https://github.com/weyloki/LUMA/releases/latest). Click **Update** in the notification or open **Settings → Check for updates**. From **1.2.5** onward, automatic installation requires a valid LUMA signature, matching file size and SHA-256 digest.

**On 1.2.2 or earlier**, update manually once. Right-click LUMA in the system tray, choose **Close application** and replace the old EXE with the new one. The same steps work if Windows prevents the built-in updater from replacing the file.

## FAQ

<details>
<summary><b>My login code expired. What should I do?</b></summary>

The code lasts about five minutes. Request a new one in LUMA and try again at [ya.ru/device](https://ya.ru/device). Only enter your password on Yandex’s website.

</details>

<details>
<summary><b>How do I launch LUMA in the system tray?</b></summary>

Run `LUMA-Liquid.exe --tray`. Launching the EXE again brings the existing window to the front.

</details>

<details>
<summary><b>Where are my settings?</b></summary>

Settings and the log live in `%APPDATA%\yamusic-rs`. LUMA keeps the original project’s directory name. Your themes are in `glass-v1.json`.

</details>

### Verify the EXE

“Unknown publisher” means Windows could not verify the publisher of the EXE. Version 1.2.6 has no Authenticode signature. LUMA checks the separate `.sig` file during updates. [SmartScreen](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation) also considers download reputation.

Run this in PowerShell in the folder containing the EXE and compare the result with the SHA-256 digest for that file in the [matching release](https://github.com/weyloki/LUMA/releases).

```powershell
Get-FileHash .\LUMA-Liquid.exe -Algorithm SHA256
Get-AuthenticodeSignature .\LUMA-Liquid.exe | Format-List Status,SignerCertificate
```

A matching hash confirms that you downloaded the same file. If the hash or signature differs from the release information, or your antivirus reports a threat, do not run the file. Keep protection enabled.

[Code signing policy](docs/LUMA-updates.md#code-signing-policy) · [How to verify the update signature](docs/LUMA-updates.md#как-проверить-скачанный-файл)

<details>
<summary><b>How does playback work?</b></summary>

After sign-in, LUMA gets your library and recommendations from Yandex Music. When you click Play, the Slint interface sends a command to the Rust playback engine. Audio streams and decodes on a separate thread. LUMA caches cover art and page data locally.

[Architecture](docs/ARCHITECTURE.md) · [Building from source](CONTRIBUTING.md) · [Publishing updates](docs/LUMA-updates.md) (in Russian)

</details>

## Help and contributions

[Ask a question, report a bug or suggest a feature](https://github.com/weyloki/LUMA/issues/new/choose). You can write in English. Include the LUMA version from **Settings → About**, your Windows version and steps to reproduce the bug. Hide personal details, playlists and login codes in screenshots. For sensitive reports, follow the [security policy](SECURITY.md#in-english).

LUMA is an independent fork of [Yandex Music RS](https://github.com/SpolzerMod/yamusic-rs) © 2026 Spolzer. It is unaffiliated with Yandex. Thanks to the [upstream contributors](https://github.com/SpolzerMod/yamusic-rs/graphs/contributors).

[GNU GPL 3.0](LICENSE) · [Support LUMA](https://www.donationalerts.com/r/whtesorrow)
