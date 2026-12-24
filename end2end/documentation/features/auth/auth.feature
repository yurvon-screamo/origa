# language: ru

Функция: Вход и согласие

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
