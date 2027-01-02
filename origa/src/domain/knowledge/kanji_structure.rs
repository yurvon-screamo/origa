//! Learning rules over the kanji tiles (US-2, UC-4): which kanji look
//! alike, which components tell two look-alikes apart, which kanji are too
//! alike to meet in one acquaintance hand.
//!
//! Similarity is the Jaccard index over the weighted components of two
//! kanji. A component is a tile of [`crate::dictionary::kanji_components`]:
//! its key is the element for a named tile and its strokes for an unnamed
//! one; two tiles are the same component only when their keys are equal.
//! The weight of a component is its number of strokes, so 寺 weighs more
//! than 扌 and 持 is closer to 待 (shares 寺) than to 扶 (shares 扌). Until
//! the dictionary is loaded every kanji has no components: similarity is 0
//! and the neighbour list is empty.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::dictionary::kanji::{get_all_kanji, get_kanji_info};
use crate::dictionary::kanji_components::{StrokeTile, is_kanji_components_loaded, kanji_tiles};

/// Identity key of a component: the element of a named tile, `#` plus its
/// strokes for an unnamed one.
pub type ComponentKey = String;

/// Weighted components of a kanji, deduplicated by key, in cutting order.
/// Empty for a kanji without tiles.
pub fn weighted_components(kanji: char) -> Vec<(ComponentKey, f32)> {
    let mut seen = HashSet::new();
    kanji_tiles(kanji)
        .iter()
        .filter(|tile| seen.insert(tile.key()))
        .map(|tile| (tile.key(), tile.strokes.len() as f32))
        .collect()
}

/// Weighted Jaccard index of two component lists, in `0.0..=1.0`.
pub fn similarity_of(a: &[(ComponentKey, f32)], b: &[(ComponentKey, f32)]) -> f32 {
    let right: HashMap<&ComponentKey, f32> = b.iter().map(|(k, w)| (k, *w)).collect();
    let sum = |list: &[(ComponentKey, f32)]| -> f32 { list.iter().map(|(_, w)| w).sum() };
    let shared: f32 = a
        .iter()
        .filter_map(|(key, weight)| right.get(key).map(|other| weight.min(*other)))
        .sum();
    let union = sum(a) + sum(b) - shared;
    if union == 0.0 {
        return 0.0;
    }
    shared / union
}

/// Share of the lighter kanji's components present in the other one, in
/// `0.0..=1.0`. The acquaintance hand reads it as «too alike» (NFT-2).
pub fn shared_ratio(a: char, b: char) -> f32 {
    shared_ratio_of(&weighted_components(a), &weighted_components(b))
}

/// [`shared_ratio`] over component lists: the shared weight divided by the
/// weight of the lighter list; 0.0 when either list is empty.
pub fn shared_ratio_of(a: &[(ComponentKey, f32)], b: &[(ComponentKey, f32)]) -> f32 {
    let right: HashSet<&ComponentKey> = b.iter().map(|(key, _)| key).collect();
    let shared: f32 = a
        .iter()
        .filter(|(key, _)| right.contains(key))
        .map(|(_, weight)| weight)
        .sum();
    let total_a: f32 = a.iter().map(|(_, w)| w).sum();
    let total_b: f32 = b.iter().map(|(_, w)| w).sum();
    let lighter = total_a.min(total_b);
    if lighter == 0.0 {
        return 0.0;
    }
    shared / lighter
}

/// Similarity of two kanji, see the module doc. A kanji against itself is 1.
pub fn similarity(a: char, b: char) -> f32 {
    if a == b {
        return 1.0;
    }
    similarity_of(&weighted_components(a), &weighted_components(b))
}

/// Components that differ between two kanji: (only in the first, only in
/// the second) by tile label, an unnamed tile as `?`. `None` when either
/// kanji has no tiles or the two share every component.
pub fn distinguishing(a: char, b: char) -> Option<(Vec<String>, Vec<String>)> {
    let a_keys: HashSet<ComponentKey> = kanji_tiles(a).iter().map(StrokeTile::key).collect();
    let b_keys: HashSet<ComponentKey> = kanji_tiles(b).iter().map(StrokeTile::key).collect();
    if a_keys.is_empty() || b_keys.is_empty() {
        return None;
    }
    let only = |tiles: &[StrokeTile], other: &HashSet<ComponentKey>| -> Vec<String> {
        let mut seen = HashSet::new();
        tiles
            .iter()
            .filter(|tile| !other.contains(&tile.key()) && seen.insert(tile.key()))
            .map(StrokeTile::label)
            .collect()
    };
    let a_only = only(kanji_tiles(a), &b_keys);
    let b_only = only(kanji_tiles(b), &a_keys);
    if a_only.is_empty() && b_only.is_empty() {
        return None;
    }
    Some((a_only, b_only))
}

/// Weighted components of every kanji that has tiles. Built once BOTH the
/// kanji dictionary and the components dictionary are loaded: an index
/// built against either missing would stay empty for the whole process, so
/// until then an empty table is returned and nothing is cached.
fn components_index() -> &'static HashMap<char, Vec<(ComponentKey, f32)>> {
    static INDEX: OnceLock<HashMap<char, Vec<(ComponentKey, f32)>>> = OnceLock::new();
    static EMPTY: OnceLock<HashMap<char, Vec<(ComponentKey, f32)>>> = OnceLock::new();
    if !crate::dictionary::kanji::is_kanji_loaded() || !is_kanji_components_loaded() {
        return EMPTY.get_or_init(HashMap::new);
    }
    INDEX.get_or_init(|| {
        get_all_kanji()
            .into_iter()
            .filter(|kanji| !kanji_tiles(*kanji).is_empty())
            .map(|kanji| (kanji, weighted_components(kanji)))
            .collect()
    })
}

fn level_order(kanji: char) -> u8 {
    get_kanji_info(&kanji.to_string())
        .map(|info| info.jlpt().as_number())
        .unwrap_or(u8::MAX)
}

/// Kanji that share at least one component with `kanji`, most alike first.
/// Ties break by JLPT level (easier first), then by the character itself, so
/// the order is the same under every run. Empty for a kanji without tiles.
pub fn neighbours(kanji: char, limit: usize) -> Vec<char> {
    let index = components_index();
    let Some(target) = index.get(&kanji) else {
        return Vec::new();
    };
    let mut scored: Vec<(std::cmp::Reverse<f32>, u8, char)> = index
        .iter()
        .filter(|(other, _)| **other != kanji)
        .filter_map(|(other, parts)| {
            let score = similarity_of(target, parts);
            (score > 0.0).then_some((std::cmp::Reverse(score), level_order(*other), *other))
        })
        .collect();
    scored.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.1.cmp(&b.1))
            .then(a.2.cmp(&b.2))
    });
    scored
        .into_iter()
        .take(limit)
        .map(|(_, _, kanji)| kanji)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(items: &[(&str, f32)]) -> Vec<(ComponentKey, f32)> {
        items.iter().map(|(k, w)| ((*k).to_string(), *w)).collect()
    }

    #[rstest::rstest]
    #[case::half_shared(
        parts(&[("扌", 1.0), ("寺", 2.0)]),
        parts(&[("彳", 1.0), ("寺", 2.0)]),
        0.5
    )]
    #[case::a_light_shared_component_scores_lower(
        parts(&[("扌", 1.0), ("寺", 2.0)]),
        parts(&[("扌", 1.0), ("夫", 2.0)]),
        0.2
    )]
    #[case::disjoint(parts(&[("日", 1.0)]), parts(&[("月", 1.0)]), 0.0)]
    #[case::one_side_empty(parts(&[]), parts(&[("月", 1.0)]), 0.0)]
    #[case::identical(parts(&[("日", 1.0)]), parts(&[("日", 1.0)]), 1.0)]
    fn similarity_of_is_the_weighted_jaccard_index(
        #[case] a: Vec<(ComponentKey, f32)>,
        #[case] b: Vec<(ComponentKey, f32)>,
        #[case] expected: f32,
    ) {
        assert!((similarity_of(&a, &b) - expected).abs() < 1e-6);
    }

    #[test]
    fn shared_ratio_is_the_share_of_the_lighter_kanji() {
        let mochi = parts(&[("扌", 3.0), ("寺", 6.0)]);
        let tai = parts(&[("彳", 3.0), ("寺", 6.0)]);
        let big = parts(&[("彳", 3.0), ("寺", 6.0), ("日", 4.0)]);

        assert!((shared_ratio_of(&mochi, &tai) - 2.0 / 3.0).abs() < 1e-6);
        assert!((shared_ratio_of(&mochi, &big) - 2.0 / 3.0).abs() < 1e-6);
        assert_eq!(shared_ratio_of(&mochi, &[]), 0.0);
        assert_eq!(shared_ratio_of(&[], &tai), 0.0);
    }

    #[test]
    fn an_unnamed_component_matches_by_its_strokes_only() {
        // A door of two unnamed leaves against a kanji holding the same
        // left leaf, one holding the same right leaf, and one holding a
        // leaf of other strokes.
        let door = parts(&[("#M0,0", 2.0), ("#M9,9", 3.0)]);
        let same_left = parts(&[("日", 4.0), ("#M0,0", 2.0)]);
        let same_right = parts(&[("#M1,1", 2.0), ("#M9,9", 3.0)]);
        let stranger = parts(&[("#M1,1", 2.0), ("#M5,5", 3.0)]);

        // The ratio is symmetric: it is measured against the lighter list.
        assert!((shared_ratio_of(&door, &same_left) - 2.0 / 5.0).abs() < 1e-6);
        assert!((shared_ratio_of(&same_left, &door) - 2.0 / 5.0).abs() < 1e-6);
        assert!((shared_ratio_of(&door, &same_right) - 3.0 / 5.0).abs() < 1e-6);
        assert_eq!(shared_ratio_of(&door, &stranger), 0.0);
        assert_eq!(similarity_of(&door, &stranger), 0.0);
        assert!((similarity_of(&door, &same_right) - 3.0 / 7.0).abs() < 1e-6);
    }
}
