# Вход и согласие

## Что видит пользователь

- Публичный экран входа (экран /login) — login; размеры: desktop, mobile.
- Согласие на загрузку ресурсов — consent-screen; размеры: desktop, mobile.

Состояния, которые здесь не снимаются:

- нативные OAuth-кнопки недоступны в браузерной сборке (excluded-tauri-oauth-buttons)

<!-- references:generated -->
## План и факт

«План» — эталон из дизайна (каталог `design/`), «факт» — снимок текущей реализации. Строка — состояние, его экран и размер; связь состояния с эталоном ведёт таблица `documentation/design-references.toml`. Блок между маркерами `references:generated` собирает команда `gen-references`, руками его не менять.

| Состояние | Экран | Размер | Факт | План |
| --- | --- | --- | --- | --- |
| `page-login` Публичный экран входа | login | desktop | ![факт](screenshots/login--login--desktop--ru-RU.png) | ![план](../../../../design/screens/login/Login.png) |
| `page-login` Публичный экран входа | login | mobile | ![факт](screenshots/login--login--mobile--ru-RU.png) | ![план](../../../../design/screens/login/LoginMobile.png) |
| `surface-download-consent` Согласие на загрузку ресурсов | consent-screen | desktop | ![факт](screenshots/consent--consent-screen--desktop--ru-RU.png) | ![план](../../../../design/screens/consent/OfflineConsent.png) |
| `surface-download-consent` Согласие на загрузку ресурсов | consent-screen | mobile | ![факт](screenshots/consent--consent-screen--mobile--ru-RU.png) | ![план](../../../../design/screens/consent/OfflineConsentMobile.png) |

<!-- /references:generated -->

## Что может сделать пользователь

- Согласие на загрузку ресурсов — открыть экран /.
- Публичный экран входа — зайти в раздел /login.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-login | /login | covered |
| surface-download-consent | — | covered |
| excluded-tauri-oauth-buttons | /login | excluded |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
