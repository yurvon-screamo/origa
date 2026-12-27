//! Индексы контента JLPT из словарей домена (uwuwu#3104). Механика JLPT под
//! замену, uwuwu#3164: правило собрано в одном месте, чтобы замена его нашла.

use std::collections::HashSet;

use crate::dictionary::counters::COUNTERS;
use crate::dictionary::grammar::GRAMMAR_RULES;
use crate::dictionary::kanji::KANJI_DICTIONARY;

use super::JapaneseLevel;
use super::jlpt_content::JlptContent;

impl JlptContent {
    /// Кандзи по уровням из загруженного словаря кандзи.
    pub fn index_kanji(&mut self) {
        let Some(db) = KANJI_DICTIONARY.get() else {
            tracing::warn!("JLPT: kanji dictionary not loaded, skipping kanji index");
            return;
        };

        for level in JapaneseLevel::ALL {
            let kanji_list = db.get_kanji_list(&level);
            let set: HashSet<String> = kanji_list.iter().map(|k| k.kanji().to_string()).collect();
            if !set.is_empty() {
                self.kanji_by_level.insert(level, set);
            }
        }

        tracing::info!(
            "JLPT kanji indexed ({} entries)",
            self.kanji_by_level
                .values()
                .map(HashSet::len)
                .sum::<usize>()
        );
    }

    /// Правила грамматики по уровням из загруженных правил.
    pub fn index_grammar(&mut self) {
        let Some(rules) = GRAMMAR_RULES.get() else {
            tracing::warn!("JLPT: grammar rules not loaded, skipping grammar index");
            return;
        };

        for rule in rules.iter() {
            self.grammar_by_level
                .entry(*rule.level())
                .or_default()
                .insert(rule.rule_id().to_string());
        }

        tracing::info!(
            "JLPT grammar indexed ({} entries)",
            self.grammar_by_level
                .values()
                .map(HashSet::len)
                .sum::<usize>()
        );
    }

    /// Счётные суффиксы по уровням из загруженного реестра.
    pub fn index_counters(&mut self) {
        match COUNTERS.get() {
            Some(entries) if !entries.is_empty() => {
                for entry in entries {
                    self.counters_by_level
                        .entry(entry.level())
                        .or_default()
                        .insert(entry.suffix().to_string());
                }
                tracing::info!(
                    "JLPT counters indexed ({} entries)",
                    self.counters_by_level
                        .values()
                        .map(HashSet::len)
                        .sum::<usize>()
                );
            },
            _ => tracing::warn!("JLPT: counters registry not loaded, skipping counter index"),
        }
    }
}
