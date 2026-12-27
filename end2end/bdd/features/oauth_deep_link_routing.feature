# language: ru
Функция: Маршрутизация deep-link в oauth-листенере
  Баг #1482: oauth-листенер прогонял через process_oauth_url любой origa:// URL,
  и чужие deep-link (selftest-проба android-smoke, шорткат «добавить слово»)
  ронялись в error-ветку → error-строка в консоли (tracing-wasm шлёт её через
  console.log) + ложный алерт «unsupported callback»
  на /login. Фикс: предикат is_auth_callback_url в трёх путях входа — oauth
  слушает только auth-callback URL (origa://auth/callback*).

  Приложение запускается в моке window.__TAURI__ (транспортная граница
  core/tauri.rs): юзер не-auth, открыт /login — состояние бага #1482.

  Сценарий: Чужой deep-link событие молчит на странице входа
    Допустим приложение запущено в моке Tauri без сессии
    Когда приходит deep-link "origa://selftest-ocr"
    Тогда ошибки oauth на странице входа нет

  Сценарий: Чужой deep-link при старте приложения молчит на странице входа
    Допустим приложение запущено в моке Tauri без сессии с текущим deep-link "origa://add?source=camera"
    Тогда ошибки oauth на странице входа нет

  Сценарий: Настоящий auth-callback запускает OAuth-обмен
    Допустим приложение запущено в моке Tauri без сессии
    Когда приходит deep-link "origa://auth/callback?code=e2e-stale-code"
    Тогда запрос обмена кода уходит в TrailBase

  # uwuwu#3181: отказ входа показывает фразу по причине; сырой текст ответа
  # сервера и транспорта уходит только в tracing. Обмен кода подменён роутом,
  # deep-link приходит через слушатель приложения (production-путь
  # handle_oauth_callback_desktop → oauth_failure_message → блок oauth-error).
  Сценарий: Отказ обмена кода показывает фразу, а не ответ сервера
    Допустим приложение запущено в моке Tauri без сессии на русском
    И обмен кода отвечает статусом 400 с текстом "Token exchange failed: Bad Request"
    Когда приходит deep-link "origa://auth/callback?code=e2e-refused-code"
    Тогда блок ошибки входа показывает фразу "Вход не завершился" без текста "Bad Request"

  Сценарий: Отказ обмена кода по сети показывает фразу про сеть
    Допустим приложение запущено в моке Tauri без сессии на русском
    И обмен кода обрывается по сети
    Когда приходит deep-link "origa://auth/callback?code=e2e-network-code"
    Тогда блок ошибки входа показывает фразу "Проблема с сетью" без текста "Network error"

  Сценарий: Отказ пользователя на странице провайдера не показывает ошибку входа
    Допустим приложение запущено в моке Tauri без сессии на русском
    Когда приходит deep-link "origa://auth/callback?error=access_denied&state=e2e"
    Тогда отказ входа распознан как отмена пользователя
    И блок ошибки входа не показан


  # Исходный симптом uwuwu#3181: кнопка Apple на устройстве Apple ведёт на
  # нативный лист (invoke plugin:aswebauth|sign_in_with_apple). Мок держит
  # инвок pending и отвергает его строкой плагина; путь: кнопка →
  # open_oauth_url → native_apple_sign_in → classify_plugin_error →
  # handle_oauth_result → блок oauth-error.
  Сценарий: Отказ Apple с кодом 1000 показывает совет войти другим способом
    Допустим приложение запущено в моке Tauri без сессии на русском на устройстве Apple
    Когда пользователь нажимает кнопку Apple
    И окно входа Apple отвечает ошибкой "apple sign-in failed (code 1000): The operation couldn't be completed. (com.apple.AuthenticationServices.AuthorizationError error 1000.) (check that the installed build embeds the Sign in with Apple entitlement and the device is signed into iCloud)"
    Тогда блок ошибки входа показывает фразу "недоступен на устройстве" без текста "entitlement"
    И экран входа снова доступен

  Сценарий: Отмена окна Apple не показывает ошибку входа
    Допустим приложение запущено в моке Tauri без сессии на русском на устройстве Apple
    Когда пользователь нажимает кнопку Apple
    И окно входа Apple отвечает ошибкой "cancelled"
    Тогда экран входа снова доступен
    И блок ошибки входа не показан
