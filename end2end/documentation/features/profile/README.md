# Профиль

## Что видит пользователь

- Экран профиля (экран /profile) — profile-form, profile-settings; размеры: desktop, mobile.

<!-- references:generated -->
## План и факт

«План» — эталон из дизайна (каталог `design/`), «факт» — снимок текущей реализации. Строка — состояние, его экран и размер; связь состояния с эталоном ведёт таблица `documentation/design-references.toml`. Блок между маркерами `references:generated` собирает команда `gen-references`, руками его не менять.

| Состояние | Экран | Размер | Факт | План |
| --- | --- | --- | --- | --- |
| `page-profile` Экран профиля | profile-form | desktop | ![факт](screenshots/profile--profile-form--desktop--ru-RU.png) | ![план](../../../../design/screens/profile/Profile.png) |
| `page-profile` Экран профиля | profile-form | mobile | ![факт](screenshots/profile--profile-form--mobile--ru-RU.png) | ![план](../../../../design/screens/profile/ProfileMobile.png) |
| `page-profile` Экран профиля | profile-settings | desktop | ![факт](screenshots/profile--profile-settings--desktop--ru-RU.png) | ![план](../../../../design/screens/profile/Profile.png) |
| `page-profile` Экран профиля | profile-settings | mobile | ![факт](screenshots/profile--profile-settings--mobile--ru-RU.png) | ![план](../../../../design/screens/profile/ProfileMobile.png) |

<!-- /references:generated -->

## Что может сделать пользователь

- Экран профиля — открыть экран /profile.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-profile | /profile | covered |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
