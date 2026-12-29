# Origa　「オリガ」

🇬🇧 English | [🇷🇺 Русский](./README.ru.md) | [🇰🇷 한국어](./README.ko.md) | [🇻🇳 Tiếng Việt](./README.vi.md)

---

[![Code Coverage](https://qlty.sh/badges/f033b9b5-49df-4fa4-8b1f-3ef3947c0d5f/coverage.svg)](https://qlty.sh/gh/yurvon-screamo/projects/origa)
[![Maintainability](https://qlty.sh/badges/f033b9b5-49df-4fa4-8b1f-3ef3947c0d5f/maintainability.svg)](https://qlty.sh/gh/yurvon-screamo/projects/origa)

[![Origa — Learn Japanese in your own language, all in one app](https://api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=1256172&theme=dark)](https://www.producthunt.com/products/origa-app-to-learn-japanese?embed=true&utm_source=badge-featured&utm_medium=badge&utm_campaign=badge-origa)

**Learn Japanese without an English middleman.**

オリガ is an app for learning Japanese from what you read, watch and listen to, in your own language: on-device OCR and speech recognition turn what you meet into FSRS-scheduled cards. Inside: built-in dictionaries with ~99K words in English, Russian, Korean and Vietnamese, 675 grammar rules N5–N1, kanji, 200K+ phrases. Review and dictionaries work offline; no setup is required. 7 platforms.

Spaced repetition algorithms (FSRS), built-in OCR, text and audio recognition. OCR and audio-file transcription run on your device (except on macOS, which uses the system speech recognition service); live speech recognition uses the OS service on macOS/iOS/Android and Whisper WASM elsewhere. An internet connection is needed for sign-in, content download and sync.

**Website:** <https://origa.uwuwu.net> · **Web app:** <https://app.origa.uwuwu.net>

![Origa main dashboard](origa_landing/public/images/en.hero.png)

---

## 🎯 Principles

* **Learn from your own content:** you choose what to study. The app adapts to what you already know and what you're reading, watching, or listening to right now.
* **Smart algorithms:** FSRS spaced repetition system (like Anki) optimizes review intervals for each word.
* **Privacy:** the OCR model runs on your device — photos never leave it. Audio transcription also runs on-device, except on macOS where the system speech service is used. Live speech recognition uses the OS service on macOS/iOS/Android and Whisper WASM elsewhere.
* **Offline-first:** reviews, dictionaries and card creation from photos work without internet.
* **Cross-platform:** Web, Windows, Linux, macOS, Android, iOS.
* **Learn in your language:** interface and dictionaries in Russian, English, Korean and Vietnamese (Indonesian and Spanish planned; Thai and Burmese under research).
* **JLPT analytics:** track your current level and forecast your progress.

![Origa overview](origa_landing/public/images/en.all_in_one.png)

---

## ✨ Features

### Vocabulary

* Built-in dictionaries with ~99K words in English, Russian, Korean and Vietnamese, no setup required; they work offline.
* Ultra-fast card creation: just type a word or sentence in Japanese.
* Automatic recognition and extraction of vocabulary from text, photos, and audio.
* Import ready-made word sets from other popular apps and classic textbooks.
* Built-in audio bank with correct pronunciation (based on NHK and other reliable sources).

### Kanji

* Automatic furigana generation for all study content.
* Smart hiding: learned kanji no longer show furigana, training your reading skills.
* Proper kanji writing trainer.
* Built-in kanji dictionaries strictly mapped to JLPT levels N5–N1.
* Interactive kanji reading tests.

### Grammar

* Built-in structured grammar reference: 675 rules covering JLPT levels N5–N1, trained in spaced repetition.
* Contextual learning: grammar rules are explained using words you've *already* learned.
* Practical tests to reinforce grammar patterns.

### Phrases & Listening

* Built-in database of 200,000+ phrases from native Japanese content (visual novels, anime) with original voice acting.
* Automatic phrase selection for lessons based on your current vocabulary (N+1 approach).
* Listening and speech comprehension practice.
* Immersion in conversational and everyday Japanese.

![Origa learning interface](origa_landing/public/images/en.learn.png)

---

## 📥 Download

The easiest way to install Origa is the [download page](https://origa.uwuwu.net/download). It offers the right build for your system.

[![Download on the App Store](origa_landing/public/badges/app-store-en.svg)](https://apps.apple.com/app/origa-jlpt-learn-japanese/id6795012532)

Direct links (latest stable release):

| Platform | Status | Format |
| :--- | :--- | :--- |
| **Windows** | ✅ Ready | [`.exe` installer](https://github.com/yurvon-screamo/origa/releases/latest/download/Origa_x64-setup.exe) |
| **Linux** | ✅ Ready | [`.deb`](https://github.com/yurvon-screamo/origa/releases/latest/download/Origa_amd64.deb), [`.rpm`](https://github.com/yurvon-screamo/origa/releases/latest/download/Origa_x86_64.rpm) |
| **Android** | ✅ Ready | [RuStore](https://www.rustore.ru/catalog/app/net.uwuwu.origa), [`.apk`](https://github.com/yurvon-screamo/origa/releases/latest/download/origa.apk) |
| **macOS** | ✅ Ready | [Mac App Store](https://apps.apple.com/app/origa-jlpt-learn-japanese/id6795012532) |
| **iOS / iPadOS** | ✅ Ready | [App Store (iPhone, iPad)](https://apps.apple.com/app/origa-jlpt-learn-japanese/id6795012532) |

Linux — `.deb` and `.rpm` update in-app. Arch: build a local package from the release `.rpm` (no package is published for Arch). Replace `VERSION` and `TAG` with the release version (`v0.8.0-rc1` → `VERSION=0.8.0rc1`, `TAG=v0.8.0-rc1`):

```sh
mkdir -p /tmp/origa-arch && cd /tmp/origa-arch
curl -LO https://github.com/yurvon-screamo/origa/releases/download/TAG/Origa_x86_64.rpm
cat > PKGBUILD <<'EOF'
pkgname=origa-bin
pkgver=VERSION
pkgrel=1
pkgdesc="Origa desktop (local build from release rpm)"
arch=('x86_64')
url="https://origa.uwuwu.net"
license=('LicenseRef-BSL-1.1')
depends=('webkit2gtk-4.1' 'gtk3')
provides=('origa')
conflicts=('origa')
options=('!strip')
source=("Origa_${pkgver}.rpm::https://github.com/yurvon-screamo/origa/releases/download/TAG/Origa_x86_64.rpm")
sha256sums=('SKIP')
package() {
  bsdtar -xf "${srcdir}/Origa_${pkgver}.rpm" -C "${pkgdir}"
}
EOF
sed -i "s/sha256sums=('SKIP')/sha256sums=('$(sha256sum Origa_x86_64.rpm | cut -d' ' -f1)')/" PKGBUILD
makepkg
sudo pacman -U origa-bin-*.pkg.tar.zst
```

Remove with `sudo pacman -R origa-bin`. The app does not update in-app on Arch; rebuild the package from each new release. Fedora one-liner:

```sh
sudo dnf install https://github.com/yurvon-screamo/origa/releases/latest/download/Origa_x86_64.rpm
```

> All versions: review and dictionaries work offline.

All builds and release notes: [GitHub Releases](https://github.com/yurvon-screamo/origa/releases/latest).

A [web version](https://app.origa.uwuwu.net) is also available.

---

## 🌍 Interface Languages

| Languages | Status |
| :--- | :--- |
| **Russian, English, Korean, Vietnamese** | ✅ Available |
| **Indonesian, Spanish** | 📋 Planned |
| **Thai, Burmese** | 🔭 Researching (top-2 JLPT markets by test-takers) |

---

## 🏗️ Architecture & Technologies

The project is built on a modern stack that delivers native app performance with web interface flexibility.

* **Core & backend**: **Rust** for safety and high-speed data processing.
* **Desktop wrapper**: **Tauri v2** for native apps on Windows, macOS, and Linux.
* **Frontend**: **Leptos**, a reactive UI framework in Rust (WebAssembly) for instant interface response.
* **Mobile**: Native **Android** and **iOS** builds via Tauri Mobile.

---

## 🚀 Roadmap

* Social features: competitions between users.
* New exercise types: reading texts, manga, contextual sentences, audio, video.
* Localization: add Indonesian and Spanish; research Thai and Burmese (top JLPT markets).

---

## 📊 Comparison with Other Apps

*How Origa compares to popular tools and how you can use them together.*

### Anki

A powerful and flexible spaced repetition app for any material.

* **When to use Anki:** you need absolute customization freedom, custom HTML/CSS cards, or you're studying many subjects beyond Japanese.
* **Origa's advantage:** save time creating cards, quickly load your content, with vocabulary + kanji + grammar in a single ecosystem.

### ReWord

A flashcard-based vocabulary memorization app.

* **When to use ReWord:** quick start and mechanical memorization of basic word lists without context.
* **Origa's advantage:** vocabulary is tied to your content, grammar, and native audio, giving you a deeper understanding of the language.

### Bunpro

A specialized grammar trainer (Grammar SRS).

* **When to use Bunpro:** you want to focus exclusively on drilling grammar rules.
* **Origa's advantage:** grammar examples are built on *words you've already learned*, so vocabulary and grammar work as a unified whole.

### WaniKani

A popular kanji and vocabulary learning service using mnemonics.

* **When to use WaniKani:** a rigid order of learning kanji by radicals from scratch works for you.
* **Origa's advantage:** you learn exactly the kanji and words you encountered today, in manga, an article, or at work.

### Duolingo

An engaging app that gradually immerses you in a language.

* **Pair with Origa:** use Duolingo for an easy start and initial vocabulary and kanji base. Origa will reinforce that material, fill grammar gaps, and transition knowledge from a gamified form into practical use.

### Migii

A serious JLPT test preparation simulator.

* **Pair with Origa:** use Migii to practice solving exam tests against the clock, and Origa to collect and reinforce all the material you need to pass those tests.

---

## 📄 License

This project is distributed under the BSL 1.1 (Business Source License 1.1).

What this means:

* ✅ You may freely use, study, and modify the code for personal purposes.
* ✅ You may build the app for yourself.
* ❌ Using the code to provide public commercial services (SaaS) or reselling it is prohibited without explicit agreement from the authors.

After a certain period (or when conditions are met), the license may convert to a more open one (e.g., Apache 2.0 or MIT).

See the LICENSE file for details.

## 📬 Contacts

* GitHub Issues: for bug reports and feature requests.
* Discussions: for general questions and idea discussions.
* Made with love for the Japanese language and technology. 🇯🇵💻
