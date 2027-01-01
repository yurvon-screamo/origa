//! Pin gate for the kanji components corpus `dictionary/kanji_components.json`
//! (uwuwu #3481), the same contract as the grammar pin keeps for
//! `grammar_v3.json`: locally a drift prints `[skip]`, in CI it fails with
//! the seen and the expected hash. On the pinned data the gates check the
//! facts the kanji mechanics rely on: full coverage, the tile distribution
//! of the design, the cut examples of the task, the look-alike pair 持 待
//! and the introduction order.

use std::{fs, path::PathBuf};

use origa::corpus::{cdn_dir, corpus_available, corpus_pin_matches};
use origa::dictionary::kanji::{
    KanjiData, get_all_kanji, get_kanji_info, init_kanji, is_kanji_loaded, kanji_difficulty_cmp,
};
use origa::dictionary::kanji_components::{
    COMPONENT_CANVAS, init_kanji_components, is_kanji_components_loaded, kanji_rest, kanji_tiles,
};
use origa::domain::{distinguishing, neighbours, shared_ratio, similarity, weighted_components};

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

/// The pin gate: loads the corpus and compares its hash with the pin.
/// `false` when the corpus is absent or drifted — a drift is a deploy
/// window, not a regression, so the marker is printed and the facts of
/// the pin are not checked.
fn load_pinned() -> bool {
    let Some(path) = load_or_skip() else {
        return false;
    };
    let Ok(bytes) = fs::read(&path) else {
        return false;
    };
    let seen = sha256_hex(&bytes);
    let pinned = PIN.split_whitespace().next().unwrap_or("");
    if seen != pinned && !corpus_pin_matches("kanji components", &path, &seen, pinned) {
        eprintln!(
            "[skip] corpus drift: seen {seen}, expected {pinned}; bump the pin in the fixtures PR"
        );
        return false;
    }
    true
}

fn elements_of(kanji: char) -> Vec<Option<char>> {
    kanji_tiles(kanji).iter().map(|tile| tile.element).collect()
}

/// Number of strokes of the named tile `element` of `kanji`.
fn strokes_of(kanji: char, element: char) -> f32 {
    kanji_tiles(kanji)
        .iter()
        .find(|tile| tile.element == Some(element))
        .unwrap_or_else(|| panic!("{kanji} has the tile {element}"))
        .strokes
        .len() as f32
}

#[test]
fn kanji_components_corpus_matches_the_pin_and_carries_the_task_facts() {
    if !load_pinned() {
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

    // No stroke is lost: the tiles of a kanji plus its `rest` are every
    // stroke of the glyph. 五 holds two strokes itself next to two tiles,
    // 言 four next to one; the total is a ratchet against a cut that drops
    // strokes (22168 = 21811 in tiles + 357 in rest, measured on the pin).
    assert_eq!(kanji_rest('五').len(), 2);
    assert_eq!(kanji_tiles('五').len(), 2);
    assert_eq!(kanji_rest('言').len(), 4);
    let strokes: usize = all
        .iter()
        .map(|kanji| {
            kanji_tiles(*kanji)
                .iter()
                .map(|tile| tile.strokes.len())
                .sum::<usize>()
                + kanji_rest(*kanji).len()
        })
        .sum();
    assert_eq!(strokes, 22168, "every stroke of every kanji is kept");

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

/// The learning rules on the pinned data (UC-4): a component is a tile, its
/// weight is its number of strokes, and two kanji are alike through the
/// tiles they share. The expected values come from the stroke counts of
/// the tiles, not from the functions under test.
#[test]
fn component_rules_hold_on_the_corpus() {
    if !load_pinned() {
        return;
    }

    // 持 = 扌 + 寺, 待 = 彳 + 寺: 寺 alone is shared.
    let (tera, te, gyou) = (
        strokes_of('持', '寺'),
        strokes_of('持', '扌'),
        strokes_of('待', '彳'),
    );
    assert!(
        (similarity('持', '待') - tera / (tera + te + gyou)).abs() < 1e-6,
        "similarity is the weighted Jaccard index"
    );
    assert!(
        (shared_ratio('持', '待') - tera / (tera + te)).abs() < 1e-6,
        "shared_ratio is the share of the lighter kanji"
    );
    assert_eq!(similarity('持', '持'), 1.0);
    assert_eq!(
        distinguishing('持', '時'),
        Some((vec!["扌".to_string()], vec!["日".to_string()]))
    );

    // 国: two 囗 tiles are one component, counted once.
    let kuni = weighted_components('国');
    let kuni_keys: Vec<&str> = kuni.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(kuni_keys, ["囗", "玉"]);
    assert_eq!(
        kuni[0].1,
        strokes_of('国', '囗'),
        "the weight is the stroke count of the first tile with that key"
    );

    // 門: two unnamed tiles are two components keyed by their strokes.
    let mon = weighted_components('門');
    assert_eq!(mon.len(), 2);
    assert!(mon.iter().all(|(key, _)| key.starts_with('#')), "{mon:?}");
    // Without a shared component every tile of each kanji tells them
    // apart; an unnamed tile is named `?` in that line.
    assert_eq!(
        distinguishing('門', '国'),
        Some((
            vec!["?".to_string(), "?".to_string()],
            vec!["囗".to_string(), "玉".to_string()]
        ))
    );
    assert_eq!(similarity('門', '国'), 0.0);

    // An atomic kanji has no components: alike with nothing, not a neighbour.
    assert!(weighted_components('長').is_empty());
    assert!(neighbours('長', 4).is_empty());
    assert_eq!(shared_ratio('長', '持'), 0.0);
    assert_eq!(distinguishing('長', '持'), None);

    // Every neighbour shares a component with its kanji.
    for kanji in "語持時駅題".chars() {
        let own: Vec<String> = weighted_components(kanji)
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        assert!(!own.is_empty(), "{kanji} has components");
        for other in neighbours(kanji, 6) {
            let shared = weighted_components(other)
                .iter()
                .any(|(key, _)| own.contains(key));
            assert!(
                shared,
                "{other} is a neighbour of {kanji} through a shared component"
            );
        }
    }
}

/// The introduction order (UC-3): `kanji_difficulty_cmp` sorts by the
/// number of tiles (0 and 1 both count as 1), then by `used_in`.
#[test]
fn kanji_difficulty_cmp_orders_by_tiles_then_used_in_on_the_corpus() {
    if !load_pinned() {
        return;
    }
    let tile_key = |kanji: char| kanji_tiles(kanji).len().max(1);
    let info = |kanji: char| {
        get_kanji_info(&kanji.to_string())
            .unwrap_or_else(|_| panic!("{kanji} is in the dictionary"))
    };

    let mut all = get_all_kanji();
    all.sort_by(|a, b| kanji_difficulty_cmp(info(*a), info(*b)));
    for pair in all.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        assert!(
            tile_key(a) <= tile_key(b),
            "{a} ({}) before {b} ({})",
            tile_key(a),
            tile_key(b)
        );
        if tile_key(a) == tile_key(b) {
            assert!(
                info(a).used_in() >= info(b).used_in(),
                "{a} and {b} have {} tiles: the more used comes first",
                tile_key(a)
            );
        }
    }

    // The tile count wins over frequency: the most used single-tile kanji
    // still comes after the least used kanji with two tiles or more.
    let one = all
        .iter()
        .copied()
        .find(|kanji| tile_key(*kanji) == 1)
        .unwrap();
    let many = all
        .iter()
        .copied()
        .rev()
        .find(|kanji| tile_key(*kanji) >= 2)
        .unwrap();
    assert!(
        info(one).used_in() > info(many).used_in(),
        "fixture: {one} is used more than {many}"
    );
    assert_eq!(
        kanji_difficulty_cmp(info(many), info(one)),
        std::cmp::Ordering::Greater
    );
    assert_eq!(
        kanji_difficulty_cmp(info(one), info(one)),
        std::cmp::Ordering::Equal
    );
}
