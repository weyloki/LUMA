# Обновления LUMA для Windows

С версии 1.2.3 плеер проверяет [релизы LUMA](https://github.com/weyloki/LUMA/releases) через 10 секунд после запуска и затем каждые 30 минут. В старых сборках указан другой репозиторий. Их нужно один раз заменить вручную.

Если версия новее установленной, появляется плашка «Доступно обновление». С версии 1.2.5 кнопка «Обновить» проверяет подпись, скачивает файл, сверяет размер и SHA-256, заменяет приложение и перезапускает его. В режиме «Только уведомлять» открывается страница релиза. Сборка 1.2.4 при переходе на 1.2.5 ещё проверяет только размер и SHA-256.

Для автоматической установки нужен стабильный релиз с числовым тегом, например `v1.2.5`. Плеер принимает EXE размером до 256 МиБ с SHA-256 от GitHub. Ссылка должна вести на файл в этом же репозитории и релизе. Для скачивания разрешён один переход с `github.com` на [хранилище файлов релизов GitHub](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) по HTTPS.

Во время установки рядом с EXE остаётся резервная копия с окончанием `.old.exe`. Если Windows не может запустить новый процесс, плеер пытается вернуть прежний файл. Если копия уже была в папке до установки, плеер не перезапишет её. В этом случае доступна ручная установка со страницы релиза.

## Code signing policy

В [релизе 1.2.6](https://github.com/weyloki/LUMA/releases/tag/v1.2.6) есть подпись обновления LUMA. Издатель Windows у этого EXE не подтверждён. Интеграция SignPath подготовлена, проект пока не получил подпись фонда.

| Что проверяем | Как |
| --- | --- |
| Издатель Windows | В свойствах EXE на вкладке «Цифровые подписи» проверьте действительность подписи и имя издателя из описания релиза. Если вкладки нет, у файла нет встроенной подписи. [SmartScreen](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation) может предупредить и о новом подписанном файле. |
| Совпадение с файлом релиза | Сверьте [SHA-256](../README.md#проверка-exe) с GitHub. Любое изменение байтов меняет сумму. |
| Происхождение сборки | Для выпусков со ссылкой «Происхождение сборки» проверьте репозиторий, тег и процесс сборки на GitHub. В [GitHub CLI](https://docs.github.com/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations) выполните `gh attestation verify LUMA-Liquid.exe -R weyloki/LUMA --source-ref refs/tags/vX.Y.Z`, подставив тег релиза. |
| Право на обновление | Встроенный ключ LUMA проверяет файл `.sig`, который связывает версию с SHA-256. Инструкция ниже позволяет повторить проверку без запуска EXE. |

За код, проверку внешних изменений и подтверждение запросов на подпись LUMA отвечает владелец репозитория [@weyloki](https://github.com/weyloki). LUMA основана на [yamusic-rs](https://github.com/SpolzerMod/yamusic-rs). Для подписи через фонд допускается только сборка из исходников LUMA в GitHub Actions с ручным подтверждением каждого запроса.

## Privacy policy

**Данные LUMA для Windows**

- **Яндекс Музыка.** Вы вводите пароль на сайте Яндекса. Для входа плеер использует код устройства. При работе с сервисом он передаёт Яндексу идентификатор устройства, токен для авторизованных запросов, запросы поиска, действия с коллекцией и сведения о воспроизведении. [Политика Яндекса](https://yandex.ru/legal/confidential/).
- **GitHub.** По умолчанию LUMA проверяет обновления при запуске и затем раз в полчаса. В запросе указаны имя пакета и версия. Проверку можно выключить в разделе «Обновления». [Политика GitHub](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement).
- **Discord.** Rich Presence по умолчанию включён. Если клиент Discord запущен, LUMA передаёт ему название трека, исполнителя, альбом, ссылку на обложку и время воспроизведения. Эту информацию могут видеть другие пользователи Discord. Rich Presence можно отключить в настройках плеера. [Политика Discord](https://discord.com/privacy).
- **На компьютере.** Плеер сохраняет настройки, идентификатор устройства, журнал, историю прослушиваний и кэш в профиле пользователя. Windows защищает сохранённые токены с помощью DPAPI. [Подробнее о хранении токенов и отзыве доступа](../SECURITY.md#как-устроена-защита).

Для удаления отключите автозапуск, выйдите из аккаунта, закройте плеер через трей и удалите EXE. Папка `%APPDATA%\yamusic-rs` может использоваться также исходным плеером. Перед удалением данных сохраните нужные настройки и темы. Скачанная музыка хранится отдельно.

**English.** LUMA connects to Yandex Music for device sign-in, search, library changes and playback synchronization. These requests can include a device ID, access token, search terms and playback activity. You enter your password on Yandex’s site. By default LUMA checks GitHub for updates with its package name and version, and shares track details with the local Discord client for Rich Presence. Discord may display these details to other users. You can turn off both features in Settings. The service privacy policies are linked above.

The Windows app stores settings, a device ID, logs, listening history and cache in the user profile. Windows protects saved tokens with DPAPI. To remove the app, disable autostart, sign out, quit from the tray and delete the EXE. Back up any data you want to keep before removing `%APPDATA%\yamusic-rs`, which can be shared with the upstream player. Music downloads are stored separately.

## Как проверить скачанный файл

Сохраните рядом EXE и файл с таким же именем и суффиксом `.sig`. Для проверки используйте доверенную копию скрипта и открытого ключа из репозитория. В PowerShell 7.2 или новее выполните команду из корня проекта.

```powershell
./tools/sign-update.ps1 -Exe ./LUMA-Liquid.exe -Version 1.2.6 -Verify
```

Файл подписи содержит 64 байта ECDSA P-256 в формате IEEE P1363. Скрипт и плеер проверяют сообщение из трёх строк ASCII, разделённых LF, без перевода строки в конце. Первая строка — `LUMA-Windows-v1`, вторая — версия без `v`, третья — SHA-256 EXE в нижнем регистре. Плеер использует [проверку ECDSA в ring](https://docs.rs/ring/latest/ring/signature/static.ECDSA_P256_SHA256_FIXED.html). Windows отдельно проверяет подпись Authenticode. Файл `.sig` предназначен для LUMA.

## Как подключить бесплатную подпись Windows

1. Ознакомьтесь с [условиями SignPath Foundation](https://signpath.org/terms) и [подайте заявку](https://signpath.org/apply). Укажите исходный проект, отличия LUMA, репозиторий, лицензию GPL-3.0-only, страницу релизов и ссылку на эту политику. У фонда отдельные требования к производным проектам и репутации. Решение принимает фонд.
2. После одобрения включите MFA, подключите [SignPath к GitHub Actions](https://docs.signpath.io/trusted-build-systems/github) и назначьте ответственного за ручное подтверждение выпусков. Установите [packaging/signpath.xml](../packaging/signpath.xml) как конфигурацию артефакта по умолчанию. Входной ZIP содержит один `LUMA-Liquid.exe`. Параметр `version` берётся из Cargo.toml.
3. В [Actions secrets](https://github.com/weyloki/LUMA/settings/secrets/actions) добавьте `SIGNPATH_API_TOKEN` с правом подачи запросов. В [Actions variables](https://github.com/weyloki/LUMA/settings/variables/actions) задайте `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG` и `SIGNPATH_SIGNING_POLICY_SLUG` из кабинета SignPath. Не публикуйте токен в репозитории. После подключения обновите статус в этой политике и добавьте атрибуцию фонда по его условиям.
4. При выпуске тега проверьте коммит и сборку в SignPath, затем подтвердите запрос в течение часа. Если задана хотя бы одна из трёх переменных, ошибка запроса, отсутствие действительной подписи SignPath Foundation или метки времени остановит выпуск. Пока все три переменные пусты, процесс явно отмечает отсутствие Authenticode.

## Как выпустить следующую версию

1. Измените версию основного пакета в корневом `Cargo.toml`. Выполните `cargo check`, чтобы обновить `Cargo.lock`.
2. После тестов отправьте тег `vX.Y.Z` с этой версией. Дождитесь [сборки и публикации](../.github/workflows/build.yml). Не создавайте релиз вручную заранее. Процесс пропускает существующий релиз.
3. Проверьте итоговый EXE, `LUMA-Liquid.exe.sha256` и ссылку на подтверждение происхождения. Для автоматической установки нужен также `LUMA-Liquid.exe.sig`.

Если настроен секрет `LUMA_SIGNING_KEY` с ключом PKCS#8 в Base64, GitHub Actions сформирует `.sig` после проверки Authenticode. Иначе скачайте **EXE из опубликованного релиза**, проверьте его происхождение и SHA-256. Выполните `./tools/sign-update.ps1 -Exe ./LUMA-Liquid.exe -Version X.Y.Z` с нужной версией и повторите с `-Verify`. Добавьте к тому же релизу только полученный `.sig`. До этого LUMA 1.2.5 и новее предложит только страницу релиза.

Не заменяйте опубликованный EXE локальной сборкой. Даже при одинаковом номере версии у неё может быть другой SHA-256. Подпись Authenticode тоже меняет байты EXE, поэтому её ставят до вычисления контрольной суммы и создания `.sig`.

## Ключ выпуска

Открытый ключ хранится в `tools/update-public.key` и встраивается в EXE. Локальный закрытый ключ хранится за пределами проекта в `%LOCALAPPDATA%\LUMA-signing\update.p8.dpapi`, зашифрован через DPAPI текущей учётной записи Windows. Не публикуйте его. Заранее обеспечьте защищённое резервное копирование ключа с учётом привязки DPAPI к профилю Windows.

Параметр `-Initialize` предназначен только для первой настройки отдельной сборки без существующих ключей. При потере ключа старые версии не смогут автоматически принять обновление с новым ключом. Потребуется ручной переход.
