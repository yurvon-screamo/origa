//! Прод-условия дедупа написаний: словарь фуриганы загружен до вызова.
//! Отдельный test binary нужен, потому что словарь живёт в process-wide
//! OnceLock и в остальных тестах ставится обрезанной фикстурой.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use origa::dictionary::furigana_dict::init_furigana_dict;
use origa::use_cases::lemma_forms;

fn install_dict() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        init_furigana_dict("入る|いる|0:い\n入る|はいる|0:はい\n一|いち|0:い\n一|いつ|0:い\n")
            .expect("furigana fixture");
    });
}

#[test]
fn verb_takes_every_reading_in_prod_conditions() {
    install_dict();
    let forms = lemma_forms("入る", true);
    // Возврат к одному чтению словаря (いる) ломает 「はいる 入る はいって».
    assert!(forms.iter().any(|form| form == "はいって"), "{forms:?}");
    assert!(forms.iter().any(|form| form == "いた"), "{forms:?}");
}

#[test]
fn non_verb_takes_only_the_primary_reading_in_prod_conditions() {
    install_dict();
    let forms = lemma_forms("一", false);
    // Возврат «все чтения для всех частей речи» поглощает 何時: いつ —
    // второе чтение 一, оно не должно считаться написанием того же слова.
    assert_eq!(forms, vec!["いち".to_string()]);
}
