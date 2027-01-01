//! Element metadata audit of `dictionary/kanji_components.json` (uwuwu
//! #3481; the former `radicals_en_audit`): the `elements` section carries
//! the records of the old radicals dictionary and must keep a Russian and
//! an English name and description for every element — an English user
//! otherwise sees empty component copy in kanji lessons. The canonical
//! names of the once mislabelled radicals are pinned against a
//! regeneration from a stale source.
//!
//! Run: `cargo test -p origa --test kanji_components_audit`.

use std::{fs, path::PathBuf};

use origa::dictionary::kanji_components::{all_component_info, init_kanji_components};
use origa::domain::NativeLanguage;

fn components_path() -> PathBuf {
    origa::corpus::cdn_dir()
        .join("dictionary")
        .join("kanji_components.json")
}

fn load() -> bool {
    let path = components_path();
    if !origa::corpus::corpus_available("kanji_components_audit", &path) {
        return false;
    }
    if let Err(error) = load_file(&path) {
        panic!("shipped kanji_components.json must load: {error}");
    }
    true
}

fn load_file(path: &std::path::Path) -> Result<(), String> {
    let json = fs::read_to_string(path).map_err(|e| e.to_string())?;
    init_kanji_components(&json).map_err(|e| e.to_string())
}

#[test]
fn every_element_carries_russian_and_english_copy() {
    if !load() {
        return;
    }
    let elements = all_component_info();

    assert!(!elements.is_empty(), "the shipped file must carry elements");
    for info in &elements {
        for lang in [NativeLanguage::Russian, NativeLanguage::English] {
            assert!(
                !info.name(&lang).is_empty(),
                "element {} must carry a {:?} name",
                info.element(),
                lang
            );
            assert!(
                !info.description(&lang).is_empty(),
                "element {} must carry a {:?} description",
                info.element(),
                lang
            );
        }
    }
}

/// Elements that shipped with non-canonical Russian labels before the
/// EN migration (虍 as «Кошка», 无 as «Бесконечность» — the opposite of its
/// meaning). Guards the `elements` section against a regeneration from a
/// stale source. Spot list, not exhaustive.
#[test]
fn previously_mislabelled_elements_carry_canonical_names() {
    if !load() {
        return;
    }
    let expected: &[(char, &str, &str)] = &[
        ('虍', "Тигр", "Tiger"),
        ('巛', "Извилистая река", "Winding river"),
        ('酉', "Сосуд для сакэ", "Sake vessel"),
        ('廾', "Две руки", "Two hands"),
        ('凵', "Сосуд", "Receptacle"),
        ('艮', "Остановка", "Stopping"),
        ('辰', "Знак дракона", "Zodiac dragon"),
        ('无', "Ничто", "Nothing"),
        ('飛', "Полёт", "Fly"),
        ('韋', "Выделанная кожа", "Tanned leather"),
        ('厂', "Утёс", "Cliff"),
        ('歹', "Смерть", "Death"),
        ('夂', "Медленный шаг", "Slow step"),
        ('彳', "Идущий", "Going man"),
        ('攵', "Удар", "Tap"),
        ('囗', "Ограда", "Enclosure"),
        ('黹', "Вышивка", "Embroidery"),
        ('止', "Стоп", "Stop"),
        ('亡', "Гибель", "Perish"),
    ];

    let elements = all_component_info();
    for &(element, ru_name, en_name) in expected {
        let info = elements
            .iter()
            .find(|info| info.element() == element)
            .unwrap_or_else(|| panic!("element {element} must exist in the shipped file"));
        assert_eq!(
            info.name(&NativeLanguage::Russian),
            ru_name,
            "{element}: RU name"
        );
        assert_eq!(
            info.name(&NativeLanguage::English),
            en_name,
            "{element}: EN name"
        );
    }

    let desc_expectations: &[(char, &str, &str)] = &[
        ('虍', "тигра", "tiger"),
        ('酉', "сакэ", "sake"),
        ('无', "ничто", "nothing"),
        ('艮', "гора", "mountain"),
    ];
    for &(element, ru_keyword, en_keyword) in desc_expectations {
        let info = elements
            .iter()
            .find(|info| info.element() == element)
            .unwrap_or_else(|| panic!("element {element} must exist in the shipped file"));
        assert!(
            info.description(&NativeLanguage::Russian)
                .contains(ru_keyword),
            "{element} description must mention its canonical meaning ({ru_keyword})"
        );
        assert!(
            info.description(&NativeLanguage::English)
                .to_lowercase()
                .contains(en_keyword),
            "{element} English description must mention its canonical meaning ({en_keyword})"
        );
    }
}
