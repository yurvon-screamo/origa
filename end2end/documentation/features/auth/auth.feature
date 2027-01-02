# language: ru

Функция: Вход и согласие

  @page-access-consent
  Сценарий: Consent чатбота в дизайне приложения
    Допустим пользователь открыл экран /consent
    Тогда пользователь видит: access-consent (размеры: desktop, mobile).

  @variation-access-consent-error
  Сценарий: Consent с битым запросом
    Допустим пользователь открыл экран /consent
    Тогда пользователь видит: access-consent-error (размеры: desktop, mobile).

  @page-access-connections
  Сценарий: Подключённые приложения
    Допустим пользователь открыл экран /connections
    Тогда пользователь видит: access-connections (размеры: desktop, mobile).

  @variation-access-connections-empty
  Сценарий: Подключения: пустой список
    Допустим пользователь открыл экран /connections
    Тогда пользователь видит: access-connections-empty (размеры: desktop, mobile).

  @variation-access-connections-error
  Сценарий: Подключения: ошибка загрузки
    Допустим пользователь открыл экран /connections
    Тогда пользователь видит: access-connections-error (размеры: desktop, mobile).

  @page-login
  Сценарий: Публичный экран входа
    Допустим пользователь открыл экран /login
    Тогда пользователь видит: login (размеры: desktop, mobile).

  @variation-login-oauth-error
  Сценарий: Экран входа с длинным текстом ошибки входа
    Допустим пользователь открыл экран /login
    Тогда пользователь видит: login-oauth-error (размеры: desktop, mobile).

  @surface-download-consent
  Сценарий: Согласие на загрузку ресурсов
    Допустим пользователь открыл приложение
    Тогда пользователь видит: consent-screen (размеры: desktop, mobile).

  @excluded-tauri-oauth-buttons
  Сценарий: excluded:tauri-oauth-buttons
    Допустим пользователь открыл экран /login
    Тогда кадр не снимается: нативные OAuth-кнопки недоступны в браузерной сборке
