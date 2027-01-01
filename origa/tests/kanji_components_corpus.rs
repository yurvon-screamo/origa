//! Pin gate for the kanji components corpus `dictionary/kanji_components.json`
//! (uwuwu #3481), the same contract as the grammar pin keeps for
//! `grammar_v3.json`: locally a drift prints `[skip]`, in CI it fails with
//! the seen and the expected hash. On the pinned data the gate checks the
//! facts the kanji mechanics rely on: full coverage, the tile distribution
//! of the design, the cut examples of the task and the look-alike pair
//! 持 待.

use std::{fs, path::PathBuf};

use origa::corpus::{cdn_dir, corpus_available, corpus_pin_matches};
use origa::dictionary::kanji::{KanjiData, get_all_kanji, init_kanji, is_kanji_loaded};
use origa::dictionary::kanji_components::{
    COMPONENT_CANVAS, init_kanji_components, is_kanji_components_loaded, kanji_tiles,
};
use origa::domain::{distinguishing, neighbours, shared_ratio};

const REL_PATH: &str = "dictionary/kanji_components.json";
const PIN: &str = include_str!("fixtures/cdn_kanji_components.sha256");

fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Loads `kanji.json` and `kanji_components.json` from the corpus, or
/// `None` when a file is absent (CI fails loud inside `corpus_available`).
fn load_or_skip() -> Option<PathBuf> {
    let root = cdn_dir();
    let kanji_path = root.join("dictionary").join("kanji.json");
    let components_path = root.join(REL_PATH);
    if !corpus_available("kanji dictionary", &kanji_path)
        || !corpus_available("kanji components", &components_path)
    {
        return None;
    }
    let (Ok(kanji_json), Ok(components_json)) = (
        fs::read_to_string(&kanji_path),
        fs::read_to_string(&components_path),
    ) else {
        return None;
    };
    if !is_kanji_loaded() && init_kanji(KanjiData { kanji_json }).is_err() {
        return None;
    }
    init_kanji_components(&components_json).ok()?;
    Some(components_path)
}

fn elements_of(kanji: char) -> Vec<Option<char>> {
    kanji_tiles(kanji).iter().map(|tile| tile.element).collect()
}

#[test]
fn kanji_components_corpus_matches_the_pin_and_carries_the_task_facts() {
    let Some(path) = load_or_skip() else {
        return;
    };

    // The pin gate runs before the facts — a drifted corpus is a deploy
    // window, not a regression.
    let Ok(bytes) = fs::read(&path) else {
        return;
    };
    let seen = sha256_hex(&bytes);
    let pinned = PIN.split_whitespace().next().unwrap_or("");
    if seen != pinned && !corpus_pin_matches("kanji components", &path, &seen, pinned) {
        eprintln!(
            "[skip] corpus drift: seen {seen}, expected {pinned}; bump the pin in the fixtures PR"
        );
        return;
    }

    // Coverage and the distribution of the design decision (rule R2).
    let all = get_all_kanji();
    assert_eq!(all.len(), 2135, "corpus size");
    let mut distribution = [0usize; 7];
    for kanji in &all {
        let tiles = kanji_tiles(*kanji).len();
        assert!(
            tiles <= 6,
            "{kanji}: {tiles} tiles is outside the pinned distribution"
        );
        distribution[tiles] += 1;
    }
    assert_eq!(distribution, [57, 33, 1775, 225, 39, 5, 1]);

    // The cut examples of the task.
    assert_eq!(elements_of('語'), [Some('言'), Some('五'), Some('口')]);
    assert_eq!(elements_of('持'), [Some('扌'), Some('寺')]);
    assert_eq!(elements_of('時'), [Some('日'), Some('寺')]);
    assert_eq!(elements_of('関'), [Some('門'), Some('天')]);
    assert_eq!(elements_of('箋'), [Some('竹'), Some('戔')]);
    assert_eq!(elements_of('国'), [Some('囗'), Some('玉'), Some('囗')]);
    assert_eq!(elements_of('門'), [None, None], "two unnamed door leaves");
    assert_eq!(
        elements_of('派'),
        [Some('氵'), Some('𠂢')],
        "not split: a child is outside the corpus"
    );
    assert!(kanji_tiles('長').is_empty(), "長 is atomic: no constructor");

    // Every tile has strokes and a frame inside the canvas.
    for kanji in &all {
        for tile in kanji_tiles(*kanji) {
            assert!(!tile.strokes.is_empty(), "{kanji}: a tile has strokes");
            let [x, y, w, h] = tile.frame;
            assert!(
                x >= 0.0 && y >= 0.0 && w > 0.0 && h > 0.0,
                "{kanji}: frame {tile:?}"
            );
            assert!(
                x + w <= COMPONENT_CANVAS && y + h <= COMPONENT_CANVAS,
                "{kanji}: frame {tile:?} leaves the canvas"
            );
        }
    }

    // 持 and 待 differ in 扌 vs 彳; they are look-alikes for the hand rule.
    assert_eq!(
        distinguishing('持', '待'),
        Some((vec!["扌".to_string()], vec!["彳".to_string()]))
    );
    let near = neighbours('持', 24);
    for look_alike in "待特時".chars() {
        assert!(
            near.contains(&look_alike),
            "{look_alike} is a neighbour of 持: {near:?}"
        );
    }
    assert!(
        shared_ratio('持', '待') >= 0.5,
        "too alike for one acquaintance hand"
    );
    assert!(is_kanji_components_loaded());
}
