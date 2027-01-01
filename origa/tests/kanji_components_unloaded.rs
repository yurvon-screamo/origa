//! Contract before the components dictionary is loaded (uwuwu #3481): the
//! introduction order falls back to `used_in`, no kanji is «too alike» and
//! the neighbour index is empty. Own test binary: the dictionary is a
//! process-wide table, so this file never loads it.

use origa::dictionary::kanji::{KanjiData, get_kanji_info, init_kanji, kanji_difficulty_cmp};
use origa::domain::{OrigaError, neighbours, shared_ratio, similarity};

fn load_two() -> Result<(), OrigaError> {
    let json = r#"{"kanji":[
        {"kanji":"一","jlpt":"N5","used_in":100,"popular_words":[],"description_ru":["один"],"description_en":["one"]},
        {"kanji":"二","jlpt":"N5","used_in":10,"popular_words":[],"description_ru":["два"],"description_en":["two"]}
    ]}"#;
    init_kanji(KanjiData {
        kanji_json: json.to_string(),
    })
}

#[test]
fn before_load_no_kanji_is_too_alike_and_neighbours_are_empty() {
    assert!(!origa::dictionary::kanji_components::is_kanji_components_loaded());

    assert_eq!(shared_ratio('持', '待'), 0.0);
    assert_eq!(similarity('持', '待'), 0.0);
    assert!(neighbours('持', 8).is_empty());
}

#[test]
fn before_load_the_difficulty_order_is_used_in_only() {
    load_two().unwrap();
    let first = get_kanji_info("一").unwrap();
    let second = get_kanji_info("二").unwrap();

    assert_eq!(
        kanji_difficulty_cmp(first, second),
        std::cmp::Ordering::Less
    );
    assert_eq!(
        kanji_difficulty_cmp(second, first),
        std::cmp::Ordering::Greater
    );
}
