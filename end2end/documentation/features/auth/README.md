# Вход и согласие

## Что видит пользователь

- Публичный экран входа (экран /login) — login; размеры: desktop, mobile.
- Согласие на загрузку ресурсов — consent-screen; размеры: desktop, mobile.
- Экран входа с длинным текстом ошибки входа — login-oauth-error; размеры: desktop, mobile.
- Consent чатбота в дизайне приложения (экран /consent) — access-consent; размеры: desktop, mobile.
- Consent с битым запросом — access-consent-error; размеры: desktop, mobile.
- Подключённые приложения (экран /connections) — access-connections; размеры: desktop, mobile.
- Подключения: пустой список — access-connections-empty; размеры: desktop, mobile.
- Подключения: ошибка загрузки — access-connections-error; размеры: desktop, mobile.

Состояния, которые здесь не снимаются:

- нативные OAuth-кнопки недоступны в браузерной сборке (excluded-tauri-oauth-buttons)

## Что может сделать пользователь

- Согласие на загрузку ресурсов — открыть экран /.
- Публичный экран входа — зайти в раздел /login.
- Consent чатбота — открыть экран /consent по ссылке из чатбота.
- Подключённые приложения — открыть экран /connections или перейти с профиля.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-access-consent | /consent | covered |
| variation-access-consent-error | /consent | covered |
| page-access-connections | /connections | covered |
| variation-access-connections-empty | /connections | covered |
| variation-access-connections-error | /connections | covered |
| page-login | /login | covered |
| variation-login-oauth-error | /login | covered |
| surface-download-consent | — | covered |
| excluded-tauri-oauth-buttons | /login | excluded |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
