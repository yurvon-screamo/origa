---
name: "Origa Washi Editorial"
description: "Tactile Japanese-paper editorial design system for Origa, a spaced-repetition Japanese learning app with sharp sumi-ink borders, offset flashcard stack shadows, and olive-moss accents."
---

## Overview

Origa embodies the quiet focus of a physical Japanese study notebook and printed flashcard deck. Warm washi-paper surfaces (`#F5F3EE`) reduce eye strain during long review sessions, while crisp `1px` sumi-ink borders (`#1C1C1A`) and offset card-stack edges give every card, modal, and filter button tangible paper weight. Deep olive-moss (`#3D4435`) anchors primary study actions, paired with restrained terracotta (`#A44A3F`) for difficult items and danger zones.

The target audience is dedicated Japanese language learners (Russian, English, Korean, and Vietnamese speakers) studying vocabulary, kanji, grammar, counters, and example sentences across desktop and mobile.

## Colors

Origa is a light-first washi-paper system. Surfaces step gently from warm cream canvas (`surface`) to crisp ivory flashcards (`surface-container-lowest`) and muted parchment sidebars (`surface-container-low`), maintaining high legibility for both Cyrillic/Latin UI copy and Japanese kanji/furigana.

- **Primary (`#3D4435`):** Deep olive-moss used for primary study CTAs ("УРОК", "ДАЛЕЕ", "ПОМНЮ", active learning pace, learned badges).
- **Secondary (`#1C1C1A`):** Sumi ink used for active filter chips, primary dark buttons ("Проверить", "СЛЕДУЮЩИЙ УРОК"), and crisp 1px card borders.
- **Error / Hard (`#A44A3F`):** Muted terracotta used for "СЛОЖНЫЕ" (Hard) metrics, report-problem icons, and destructive account actions.
- **Surface Hierarchy:** `surface` (`#F5F3EE`) canvas -> `surface-container-low` (`#EFECE5`) sidebar & subtle panels -> `surface-container-lowest` (`#FAF9F5`) flashcards & inputs.

```yaml
colors:
  accent: "#3D4435"
  light:
    primary: "#3D4435"
    on-primary: "#FFFFFF"
    primary-container: "#E3E6DC"
    on-primary-container: "#1E2419"
    secondary: "#1C1C1A"
    on-secondary: "#FFFFFF"
    secondary-container: "#E8E5DD"
    on-secondary-container: "#1C1C1A"
    surface: "#F5F3EE"
    on-surface: "#1C1C1A"
    surface-container-lowest: "#FAF9F5"
    surface-container-low: "#EFECE5"
    surface-container: "#E8E4DA"
    surface-container-high: "#DDD8CC"
    on-surface-variant: "#6B6962"
    outline: "#1C1C1A"
    outline-variant: "#D4CFC4"
    error: "#A44A3F"
    on-error: "#FFFFFF"
    success: "#3D4435"
    on-success: "#FFFFFF"
    warning: "#8C6D3F"
    on-warning: "#FFFFFF"
  dark:
    primary: "#C2C9B5"
    on-primary: "#171D11"
    primary-container: "#2C3324"
    on-primary-container: "#DEE5D0"
    secondary: "#E5E2DE"
    on-secondary: "#1C1C1A"
    secondary-container: "#31302E"
    on-secondary-container: "#E5E2DE"
    surface: "#161614"
    on-surface: "#F2F1EC"
    surface-container-lowest: "#1E1E1B"
    surface-container-low: "#242420"
    surface-container: "#2D2C27"
    surface-container-high: "#383731"
    on-surface-variant: "#ACABA7"
    outline: "#8E8D87"
    outline-variant: "#3D3C36"
    error: "#FFB4AB"
    on-error: "#690005"
    success: "#C2C9B5"
    on-success: "#171D11"
    warning: "#E0C088"
    on-warning: "#2A1F0A"
```

## Typography

Origa pairs an editorial serif display face (**Cormorant Garamond**) for welcoming greetings and section titles with a clean humanist sans-serif (**Noto Sans**, including Cyrillic) for body copy, translations, and Japanese/furigana pairing, plus **IBM Plex Mono** (including Cyrillic) for tracked uppercase micro-labels, keyboard shortcuts (`[ПРОБЕЛ]`, `[1]`), and numeric counters.

```yaml
typography:
  display-lg:
    fontFamily: "Cormorant Garamond"
    fontSize: 40px
    fontWeight: 400
    lineHeight: 48px
    letterSpacing: -0.5px
  display-lg-mobile:
    fontFamily: "Cormorant Garamond"
    fontSize: 30px
    fontWeight: 400
    lineHeight: 36px
    letterSpacing: -0.25px
  headline-lg:
    fontFamily: "Cormorant Garamond"
    fontSize: 36px
    fontWeight: 400
    lineHeight: 42px
    letterSpacing: -0.25px
  headline-lg-mobile:
    fontFamily: "Cormorant Garamond"
    fontSize: 28px
    fontWeight: 400
    lineHeight: 34px
    letterSpacing: -0.2px
  headline-md:
    fontFamily: "Cormorant Garamond"
    fontSize: 24px
    fontWeight: 500
    lineHeight: 30px
    letterSpacing: 0px
  title-lg:
    fontFamily: "Noto Sans"
    fontSize: 20px
    fontWeight: 500
    lineHeight: 28px
    letterSpacing: 0px
  title-md:
    fontFamily: "Noto Sans"
    fontSize: 16px
    fontWeight: 600
    lineHeight: 24px
    letterSpacing: 0.1px
  body-lg:
    fontFamily: "Noto Sans"
    fontSize: 16px
    fontWeight: 400
    lineHeight: 24px
    letterSpacing: 0px
  body-md:
    fontFamily: "Noto Sans"
    fontSize: 14px
    fontWeight: 400
    lineHeight: 20px
    letterSpacing: 0.1px
  body-sm:
    fontFamily: "Noto Sans"
    fontSize: 13px
    fontWeight: 400
    lineHeight: 18px
    letterSpacing: 0.1px
  label-lg:
    fontFamily: "Noto Sans"
    fontSize: 12px
    fontWeight: 600
    lineHeight: 16px
    letterSpacing: 1.2px
  label-md:
    fontFamily: "Noto Sans"
    fontSize: 12px
    fontWeight: 500
    lineHeight: 16px
    letterSpacing: 1.1px
  label-sm:
    fontFamily: "Noto Sans"
    fontSize: 12px
    fontWeight: 600
    lineHeight: 14px
    letterSpacing: 1px
  mono-md:
    fontFamily: "IBM Plex Mono"
    fontSize: 12px
    fontWeight: 500
    lineHeight: 16px
    letterSpacing: 0.8px
```

## Layout & Spacing

Desktop uses a fixed `220px` left navigation sidebar (`surface-container-low`) with a `1px` right border (`outline-variant`), leaving the main content area (`max-w-[1160px]`) on a fluid 12-column grid with `24px`–`40px` outer padding. Mobile (`390px`) collapses the sidebar into a fixed bottom navigation bar (`64px` height, 6 tabs) with `16px` horizontal page padding. Lesson, Auth, and Onboarding flows omit the app shell and center their content cleanly.

```yaml
spacing:
  gutter-xs: 4px
  gutter-sm: 8px
  gutter-md: 16px
  gutter-lg: 24px
  gutter-xl: 32px
  section: 40px
  page-margin: 24px
```

## Elevation & Depth

Origa rejects soft drop shadows and glassmorphism (`backdrop-blur` is forbidden). Depth is achieved exclusively through:
1. **Crisp 1px sumi-ink borders (`border-light-outline`)** around primary cards, inputs, filter chips, and buttons.
2. **Physical card-stack offset (`shadow-[4px_4px_0_0_#FAF9F5,5px_5px_0_0_#1C1C1A]`)** on flashcards, progress summary cards, and modals, evoking a stacked deck of study cards.
3. **Subtle divider lines (`border-light-outline-variant`)** inside cards and tables.

## Shapes

Origa uses sharp, architectural `0px` corners across all cards, buttons, inputs, and badges, reinforcing the printed-paper and index-card metaphor. Only circular radio indicators and the mascot avatar use `full` (`9999px`).

```yaml
rounded:
  none: 0px
  sm: 2px
  DEFAULT: 0px
  md: 0px
  lg: 0px
  full: 9999px
```

## Motion & Micro-interaction

Interactions feel crisp and tactile, like turning an index card or stamping a page. State transitions land immediately (`100ms`), while drawers and modals slide or appear cleanly without bounce.

```yaml
motion:
  state-change:
    duration: 100ms
    delay: 0ms
    timingFunction: ease-out
  surface-enter:
    duration: 200ms
    delay: 0ms
    timingFunction: cubic-bezier(0.2, 0, 0, 1)
  surface-exit:
    duration: 150ms
    delay: 0ms
    timingFunction: cubic-bezier(0.3, 0, 1, 1)
```

## Voice & Content Strategy

- **Tone of voice:** Calm, encouraging, scholarly yet approachable. Example: *"Добрый день, origa. Готовы к занятию?"* Avoids gamified hype or exclamation overload.
- **Capitalisation:** Display headings use sentence case (*"Добрый день, origa"*, *"Счётные суффиксы"*). Navigation items, filter chips, status badges, and action buttons use **ALL CAPS** with wide letter-spacing (`ВСЕ (1)`, `УРОК`, `ДАЛЕЕ`, `ПРОПУСТИТЬ`).
- **Keyboard hints:** Desktop lesson buttons surface bracketed shortcuts directly in the label (`ДАЛЕЕ → [ПРОБЕЛ]`, `НЕ ПОМНЮ [1]`, `ПОМНЮ [2] / [ПРОБЕЛ]`).
- **Japanese typography:** Kanji always display optional furigana (`<ruby><rt>...</rt></ruby>`) above characters in `10px`–`11px` muted text.

## Components

Component implementations live as individual HTML sticker sheet files in
`components/`. Each file contains the canonical, styled HTML components with
`<!-- COMPONENT: name -->` comment markers. Read each file before use.

- **Button** → `@components/button.html` — `button-primary`, `button-icon`, `button-with-icon`
- **Card** → `@components/card.html` — `card-elevated`, `card-action`, `card-interactive`, `card-interactive-2`
- **Chip** → `@components/chip.html` — `chip-action`, `chip-input`, `chip-with-icon`
- **Input Field** → `@components/input-field.html` — `input-field-text`, `input-field-icon`
- **Typography** → `@components/typography.html` — `typography-display`, `typography-body`, `typography-label`

## Do's and Don'ts

- **Do:** Keep `0px` sharp corners on all cards, buttons, inputs, and filter chips.
- **Do:** Use `1px` dark ink borders (`border-light-outline`) and offset card-stack shadows on primary cards and modals.
- **Do:** Use tracked-out uppercase labels for navigation, filters, and buttons.
- **Don't:** Use rounded corners (`rounded-lg`, `rounded-xl`), soft blurred shadows, gradients, or `backdrop-blur`.
- **Don't:** Add unrequested gamification (streaks, XP bars, confetti) outside the authentic Origa metrics (`НОВЫЕ`, `ИЗУЧЕНО`, `В ПРОЦЕССЕ`, `СЛОЖНЫЕ`, `СЛОЖ`, `СТАБ`).
