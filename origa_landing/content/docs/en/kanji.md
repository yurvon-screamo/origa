---
title: "Kanji in Origa"
slug: /docs/kanji
locale: en
meta_title: "Kanji in Origa — Furigana, Writing, JLPT Mapping"
meta_description: "How kanji works in Origa: automatic furigana that hides as you learn, building kanji from components, JLPT-mapped kanji dictionaries, and reading tests."
target_keywords: ["japanese kanji app", "kanji learning", "kanji writing practice", "jlpt kanji", "furigana app"]
lastmod: 2026-07-23
status: ready
---

<!-- markdownlint-disable-file MD025 — frontmatter `title` is metadata, not a rendered H1; the body has a single H1 by design. -->

# Kanji

Kanji is woven through every part of Origa: vocabulary, grammar examples, phrases. This page covers the kanji-specific features: furigana behavior, building kanji from components, dictionaries, and tests.

## Automatic furigana

Every piece of Japanese text in Origa (a word, a sentence, a grammar example) gets furigana generated automatically. You do not add it manually.

The key behavior is **gradual hiding**. When you first see a kanji, furigana shows the reading above it. Once Origa considers that kanji learned (based on your reviews of cards containing it), the furigana disappears for that kanji. Other kanji in the same word keep their furigana until you learn them too.

This forces you to recall readings of kanji you have mastered, while still supporting you on kanji you are still learning.

## Building kanji from components

A kanji review has three steps. First the meaning: you pick the right meaning, and the wrong options are look-alike kanji. Then the reading: a word containing the kanji is shown without furigana over it, and you pick the whole word's reading. Finally the assembly: given the meaning and the readings, you build the kanji from component tiles placed into its structural zones. After a mistake, the answer side shows what differs — for a meaning mistake, the look-alike pair and the components that tell them apart.

The kanji detail page keeps a stroke-order reference you can watch.

## JLPT-mapped kanji dictionaries

Origa's kanji data is organized by JLPT level, from N5 through N1. When you study words at a given level, the kanji in those words is tagged with the same level. The dashboard reflects how many kanji at each level you have encountered and learned.

## Reading tests

During a lesson, you may see a card type that shows a word with hidden furigana and asks you to supply the reading. This tests whether you can read the word unaided, a different skill from recognizing the meaning.

## How kanji enters your collection

You do not usually add kanji directly. Instead:

- Vocabulary cards you create carry their kanji with them.
- Imported sets bring their kanji.
- Grammar examples reference kanji you have already encountered.

Origa tracks which kanji you have seen and learned based on your reviews of the cards that contain them.

## Related

- [Vocabulary](/docs/vocabulary)
- [How lessons work](/docs/lesson)
- [Grammar](/docs/grammar)
