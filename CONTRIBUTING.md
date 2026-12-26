# Как помочь LUMA

[Откройте issue](https://github.com/weyloki/LUMA/issues/new/choose), чтобы задать вопрос,
сообщить об ошибке или предложить функцию. Для ошибки укажите версию LUMA, систему, шаги
и ожидаемый результат. О сообщениях, которые нельзя публиковать, читайте в [SECURITY.md](SECURITY.md).

## Что учесть перед правкой

- Основная сборка LUMA выходит для Windows x64. В репозитории также есть код для Linux и Android
  из [yamusic-rs](https://github.com/SpolzerMod/yamusic-rs). Укажите, на какой системе проверяли изменения.
- Для заметных изменений интерфейса проверьте светлую и тёмную темы, свой фон и режим без анимаций.
  Если правка влияет на расход памяти или процессора, приложите измерения до и после.
- Не добавляйте в исходники шрифты, иконки и словари Яндекса. Приложение получает их
  из установленного клиента или с music.yandex.ru.
- Крупные изменения лучше заранее обсудить в [Issues](https://github.com/weyloki/LUMA/issues).

## Подготовка

Нужен Rust 1.95 или новее:

```bash
rustup update stable
git clone https://github.com/weyloki/LUMA.git
cd LUMA
```

<details>
<summary><b>Windows</b></summary>

<br>

Нужны [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) с компонентом
«Разработка классических приложений на C++» (MSVC и Windows SDK: из SDK берётся `rc.exe` для значка
и описания exe).

</details>

<details>
<summary><b>Linux</b></summary>

<br>

Нужны компилятор C и заголовки библиотек.

Debian, Ubuntu, Mint:

```bash
sudo apt install build-essential pkg-config libasound2-dev libfontconfig1-dev libfreetype-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libx11-dev libx11-xcb-dev libxcursor-dev libxi-dev libxrandr-dev
```

Fedora:

```bash
sudo dnf install gcc gcc-c++ make pkgconf-pkg-config alsa-lib-devel fontconfig-devel freetype-devel wayland-devel libxkbcommon-devel libxkbcommon-x11-devel libX11-devel libXcursor-devel libXi-devel libXrandr-devel
```

Arch:

```bash
sudo pacman -S --needed base-devel alsa-lib fontconfig freetype2 wayland libxkbcommon libxkbcommon-x11 libx11 libxcursor libxi libxrandr
```

Пакеты собираются из готового бинарника: `cargo deb --no-build` ([cargo-deb](https://github.com/kornelski/cargo-deb)),
`cargo generate-rpm` ([cargo-generate-rpm](https://github.com/cat-in-136/cargo-generate-rpm)) и `tools/appimage.sh`.
В CI для проверки сборки используется Ubuntu 22.04. При сборке на более новой системе может понадобиться более новая glibc.

</details>

<details>
<summary><b>Если Skia не скачивается</b></summary>

<br>

`skia-bindings` при сборке скачивает готовые бинарники Skia. Если не получается (корпоративный прокси,
ошибка curl), скачайте архив для своей системы с
[rust-skia/skia-binaries](https://github.com/rust-skia/skia-binaries/releases) и укажите путь:

```bash
SKIA_BINARIES_URL=file:///путь/к/skia.tar.gz cargo build --release
```

На Windows путь пишется как `file://C:/путь/к/skia.tar.gz`.

</details>

## Быстрый цикл

Релизный профиль собирается с LTO, первая сборка занимает 5–10 минут. Для работы есть профиль `fast`
и короткие команды:

```bash
cargo run-fast   # запустить приложение
cargo lint       # clippy по всему воркспейсу, предупреждения считаются ошибками
cargo tests      # тесты ядра и десктопа
```

Для изменений кода перед pull request выполните `cargo lint` и `cargo tests`.
Чтобы собрать EXE для Windows, выполните `cargo build --locked --release --bin yamusic-rs`.
Файл появится в `target/release/yamusic-rs.exe`. В релизе он называется `LUMA-Liquid.exe`.

Лог приложения пишется в `%APPDATA%\yamusic-rs\log.txt` (на Linux `~/.config/yamusic-rs/log.txt`),
в debug-сборке он дублируется в консоль.

## Где что лежит

| Папка | Что там |
| :--- | :--- |
| `crates/core` | Ядро без интерфейса: API Яндекса, звук, плеер, очередь, кэш, настройки. Его используют и десктоп, и Android. |
| `src/gui` | Связь окна с ядром: страницы, меню, модальные окна, состояние интерфейса. |
| `src/platform` | Системный слой: трей, медиаклавиши, MPRIS, автозапуск, хранение токена. |
| `ui` | Интерфейс на Slint. `classic*.slint` — классическое оформление. |
| `android` | Оболочка для Android поверх того же ядра. |
| `vendor` | Slint с нашими правками выделения текста, отличия — в `vendor/slint-1.19.1.patch`. |
| `tools` | Генерация палитры и сборка AppImage и APK. |
| `packaging` | Ярлык, значки и `PKGBUILD` для Linux. |

Подробная карта модулей и путь данных от клика до звука — в [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
Там же по шагам разобрано, [как добавить новую страницу](docs/ARCHITECTURE.md#новая-страница-от-запроса-до-экрана):
от запроса к Яндексу до компонента на экране.

Куда идти с типичными задачами:

- **Сломался запрос после обновления Яндекса** — `crates/core/src/api/client.rs` или разбор ответа
  в `crates/core/src/api/`.
- **Логика, расчёты, форматирование** — в ядро `crates/core` и обязательно с тестом. В `src/gui` остаётся
  только связь с окном.
- **Новый блок на главной** — тип блока в `crates/core/src/api/landing.rs`, компонент в `ui/landing.slint`.
- **Оформление LUMA** — цвета и размеры задаются в `ui/theme.slint`. За редактор тем отвечают `ui/editor.slint` и `src/gui/glass.rs`.
  Палитру `crates/core/src/data/palette.rs` генерирует `tools/gen_palette.py`.

## Как пишется код

Стиль — [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/) и то, как написан соседний
код. Если в файле принято по-другому, делайте как в файле.

- **Без лишнего.** Никаких абстракций «на будущее», обёрток над одной функцией и проверок «на всякий
  случай». Чем меньше кода, тем лучше.
- **Ошибки** — через `Res<T> = Result<T, String>` и `?`. Текст ошибки короткий, по-русски, без точки
  в конце: `"нет токена"`.
- **Типы:** `enum` вместо пары `bool`, `&str` и `&[T]` в аргументах, поток вместо чтения файла целиком.
- **Комментарии** — по [нормам Rust](https://doc.rust-lang.org/rustdoc/how-to-write-documentation.html), но по-русски и без воды.
- **Интерфейс** обращается к пользователю на «вы», тексты берутся из словарей оригинала, где они есть.
- **Зависимости** добавляются только при настоящей необходимости: каждая видна в размере exe.

## Скриншоты интерфейса

К изменениям интерфейса приложите снимки до и после правки при одинаковых размерах окна
и масштабе Windows. Для ошибок оформления укажите название темы и шаги в редакторе.
Оставьте в кадре только нужную часть окна. Проверьте, что на снимках нет имени аккаунта,
личных плейлистов, путей к файлам и кодов входа.

## Коммиты и pull request

- **Одна правка — один pull request.** Исправление бага и рефакторинг соседнего кода — это два PR.
- **Ветка** — от свежего `main`, название любое понятное: `fix-wave-pause`.
- **Описание PR** — по-русски. PR вливается одним коммитом, его заголовок поставит мейнтейнер.
- **Если правка закрывает issue**, напишите в описании PR `Closes #N`.
- Промежуточные коммиты внутри PR можно не причёсывать.

Результаты сборки и проверок доступны в [GitHub Actions](https://github.com/weyloki/LUMA/actions).

## Android

Нужны Android SDK и NDK r30 или новее: Skia из Slint 1.19 собрана под libc++ из NDK r30, со старым NDK
APK падает при запуске. Путь к SDK берётся из `ANDROID_HOME`.

```powershell
cd android
.\build.ps1 -Fast -Install                   # x86_64 для эмулятора и сразу поставить через adb
.\build.ps1 -Abi arm64-v8a                   # для телефона
```

Отладочная сборка подписывается отладочным ключом. Минимальная версия — Android 8 (API 26).

## Релиз

Релиз собирает [`.github/workflows/build.yml`](.github/workflows/build.yml) из тега `vX.Y.Z`, версия
в теге должна совпадать с `Cargo.toml`. Задание `release` публикует файл `LUMA-Liquid.exe`.
См. [порядок выпуска обновлений](docs/LUMA-updates.md).

---

Участвуя в проекте, вы соглашаетесь с [правилами общения](CODE_OF_CONDUCT.md), а ваш код выходит
под лицензией проекта, [GNU GPL 3.0](LICENSE).
