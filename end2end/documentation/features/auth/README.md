# Вход и согласие

## Что видит пользователь

- Публичный экран входа (экран /login) — login; размеры: desktop, mobile.
- Согласие на загрузку ресурсов — consent-screen; размеры: desktop, mobile.
- Экран входа с длинным текстом ошибки входа — login-oauth-error; размеры: desktop, mobile.

Состояния, которые здесь не снимаются:

- нативные OAuth-кнопки недоступны в браузерной сборке (excluded-tauri-oauth-buttons)

## Что может сделать пользователь

- Согласие на загрузку ресурсов — открыть экран /.
- Публичный экран входа — зайти в раздел /login.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-login | /login | covered |
| variation-login-oauth-error | /login | covered |
| surface-download-consent | — | covered |
| excluded-tauri-oauth-buttons | /login | excluded |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
