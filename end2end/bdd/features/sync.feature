# language: ru
Функция: Синхронизация данных

  Сценарий: User ID не nil после входа
    Допустим новый пользователь
    И пользователь пропустил онбординг
    Тогда user ID в IndexedDB не nil

  Сценарий: Два браузера на одном аккаунте имеют одну запись
    Допустим новый пользователь
    И пользователь пропустил онбординг
    Когда второй браузер входит в тот же аккаунт
    Тогда на сервере одна запись пользователя

  # Regression guard for the PR #303 incident: a wire-format change that trips
  # a server-side invariant (then: CHECK(json_valid(knowledge_set))) broke
  # every save_sync for existing accounts. This scenario drives a real
  # checkpoint save (toggle_favorite) and asserts both that the save_sync
  # request returned 2xx AND that the remote row on disk reflects the write —
  # catching a server-side invariant rejection (HTTP 500) without depending
  # on a flaky second UI login. See ADR-034.
  Сценарий: Данные аккаунта сохраняются на сервере
    Допустим новый пользователь
    И пользователь пропустил онбординг
    Допустим у пользователя есть добавленное слово
    Когда отмечает первую карточку избранной и дожидается сохранения
    Тогда первая карточка отмечена избранной
    И запись на сервере содержит обновлённый knowledge_set

  # Cross-device clock skew (uwuwu#3261): the delta probe asks "stamp
  # differs", not "stamp newer". The second device's clock runs ahead, its
  # push carries the larger stamp; the first device's later edit sorts
  # before it and must still reach the second device on the next restart.
  Сценарий: Второе устройство с ушедшими вперёд часами подтягивает изменение первого
    Дано новый пользователь
    И пользователь пропустил онбординг
    И у пользователя есть добавленное слово "私は本を読みます"
    Дано второе устройство входит в тот же аккаунт с часами на 5 минут вперёд
    Когда на втором устройстве переключается избранное первой карточки и дожидается сохранения
    И у пользователя есть добавленное слово "猫は可愛いです"
    Когда на втором устройстве перезагружается главная и дожидается синхронизации
    Тогда на втором устройстве количество карточек в списке слов равно 2
