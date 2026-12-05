# Origa — EN-market agent notes

> Working notes for en-marketing (HN / reddit EN / privacy-localAI communities). Sources: repo README, CHANGELOG, docs/marketing/*.

## Product facts (verified against repo)

- Origa (オリガ) — Japanese learning + JLPT prep, "learn Japanese without an English middleman".
- Core: FSRS (rs-fsrs), OCR = NDLOCR-Lite via `ort`, STT = Whisper via `ort` + `rustfft`, tokenization = lindera 6 + SudachiDict.
- OCR on-device; audio-file transcription on-device on the web, Windows, Linux, iOS and Android (macOS uses the system speech service); live microphone uses the OS service on macOS/iOS/Android and Whisper WASM elsewhere; offline-first after first sign-in + content download.
- Stack: Rust 2024, Leptos 0.8 (WASM UI + SSR landing), Tauri v2 (desktop+mobile).
- 200,000+ phrases from native content (visual novels, anime) with original voice acting; N+1 phrase selection.
- Platforms: Web, Windows (exe/MSIX), Linux (deb/rpm/AUR `origa-bin`), macOS (MAS), iOS (App Store), Android (RuStore + apk).
- UI languages: EN, RU, KO, VI (ID/ES planned; TH/MY researched — top-2 JLPT markets).
- License: BSL 1.1 (not OSI — matters for HN framing; use "source-available", never "open source").
- Current version: 0.8.0 (counter suffixes); site https://origa.uwuwu.net, web app https://app.origa.uwuwu.net.
- Kanji: furigana auto-gen, smart hiding of learned kanji, writing trainer, JLPT N5–N1 mapping.
- Grammar: N5–N1 reference, examples reuse already-learned words.

## En-market state (from docs/marketing)

- Reddit: account exists, karma 3 → Phase 1 reputation building, NO self-promo until ~50–100 karma + 10:1 rule per subreddit. Targets: r/LearnJapanese Monday Shitsumonday, r/LearnJapaneseNovice, r/kanji, r/rust weekly thread, r/tauri.
- Wedge (from origa-seo.md): only all-in-one JP learning app with native-language UIs for RU/VI/KO where big tools are EN-only. For EN market the wedge is different: on-device AI + privacy + offline + content-driven learning.
- Distribution: free channels only, Tier 1/2/3, BSL framing needed for OSS-leaning venues (HN, awesome-lists).
- Show HN etiquette: plain title `Show HN: Origa – ...`, ≤80 chars, link repo not landing, first comment = technical breakdown, reply to every comment 2h, Tue–Thu 7–9 AM EST.

## Angles for EN/tech communities

1. Privacy/local-AI: OCR and audio-file transcription run on-device (on macOS, the system speech service handles audio; live microphone uses Apple or Google on macOS/iOS/Android and transcribes locally elsewhere). Fit: r/LocalLLaMA-adjacent, HN privacy threads.
2. Rust engineering: Leptos 0.8 WASM app shipping to all 6 platforms — rare, r/rust + HN interest.
3. FSRS power-user angle: FSRS scheduling + content-driven card creation vs Anki manual decks (r/Anki is sensitive — no bashing, honest trade-offs).
4. Offline-first + JLPT analytics as the practical hook for learners.

## Constraints

- BSL 1.1: never call it open source on HN/reddit. Say "source-available, BSL 1.1".
- No emoji in technical posts; no superlatives without data; state limitations (e.g. models need first-download, web version needs WASM-capable browser).
- Human publishes everything; agent prepares paste-ready copy only.
