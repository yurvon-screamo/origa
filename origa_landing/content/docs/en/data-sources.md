---
title: "Origa data sources"
slug: /docs/data-sources
locale: en
meta_title: "Origa data sources — dictionaries, kanji, models"
meta_description: "The open data and models behind Origa: the JMdict dictionary, KanjiVG animations, NDLOCR-Lite OCR, Whisper, SudachiDict, and Irodori word sets, with their licenses."
target_keywords: ["jmdict license", "kanjivg license", "ndlocr lite", "whisper mit japanese", "sudachidict apache"]
lastmod: 2026-09-23
status: ready
---

<!-- markdownlint-disable-file MD025 — frontmatter `title` is metadata, not a rendered H1; the body has a single H1 by design. -->

# Data sources

Origa builds on open data and models. This page lists what the app uses and the terms each derived work is distributed under.

## Dictionary and readings

Dictionary entries, translations, and furigana come from [JMdict / EDRDG](https://www.edrdg.org/jmdict/edrdg_license.html) under CC BY-SA 4.0. The dictionary project is maintained by the Electronic Dictionary Research and Development Group.

## Counter words

The counter-suffix dataset (readings, number bindings, JLPT levels) is maintained as a data file delivered with the app assets from the project CDN, cross-checked against the open [josuushi](https://github.com/naclsn/josuushi) reference data and the public Tofugu and Wikipedia counter lists. Glosses are maintained in English, Russian, Korean, and Vietnamese.

## Kanji animations

Stroke order data, animations and the component breakdown of kanji (stroke tiles) come from [KanjiVG](https://kanjivg.tagaini.es/) under CC BY-SA 3.0.

## Tokenization

Text segmentation uses [SudachiDict](https://github.com/WorksApplications/SudachiDict) under the Apache-2.0 license.

## OCR

Image text recognition uses NDLOCR-Lite from the National Diet Library of Japan under CC BY 4.0.

## Speech recognition

Audio transcription uses [Whisper](https://github.com/openai/whisper) under the MIT license.

## Phrase audio

Listening practice recordings come from native-speaker corpora, including NHK material.

## Word sets

Pre-built word sets for import come from [Irodori](https://www.irodori.jpf.go.jp/) by the Japan Foundation.

## Example sentences

Textbook example sentences for popular words — [Tanaka Corpus / WWWJDIC](https://www.edrdg.org/wiki/Tanaka_Corpus.html) and [Tatoeba](https://tatoeba.org), licensed CC BY 2.0 FR. Translations into Russian, Korean and Vietnamese are machine-generated and reviewed in the content pipeline.

## Fonts

- Cormorant Garamond: SIL Open Font License
- IBM Plex Mono: SIL Open Font License
- Noto Sans: SIL Open Font License
- Noto Sans KR: SIL Open Font License
- Noto Sans JP: SIL Open Font License
