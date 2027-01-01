//! Learning rules over the kanji structure tree (US-2, NFT-2): which kanji
//! look alike, which components tell two look-alikes apart, which kanji are
//! too alike to meet in one acquaintance hand.
//!
//! Similarity is the Jaccard index over the weighted components of two
//! kanji. A component that is not a kanji of the dictionary is expanded
//! through the structure data until every part is one (吾 → 五, 口); a
//! component that is a kanji stays whole, because it is a learning unit on
//! its own (寺 in 持). The weight of a component is the number of parts in
//! its own structure, 1 for an atomic one: 寺 weighs 2 (土, 寸), 扌 weighs
//! 1, so 持 is closer to 待 (shares 寺) than to 扶 (shares 扌). A kanji
//! without components has similarity 0 with any other kanji.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::dictionary::kanji::{get_all_kanji, get_kanji_info};
use crate::dictionary::kanji_structure::{IdsNode, kanji_structure};

/// Weighted components of a kanji, deduplicated, in reading order. Empty
/// for a kanji without a structure.
pub fn weighted_components(kanji: char) -> Vec<(char, f32)> {
    let Some(IdsNode::Group { children, .. }) = kanji_structure(kanji) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut parts = Vec::new();
    for part in children.iter().flat_map(leaf_texts) {
        if get_kanji_info(&part.to_string()).is_ok() || kanji_structure(part).is_none() {
            if seen.insert(part) {
                parts.push((part, weight_of(part)));
            }
        } else {
            for (sub, _) in weighted_components(part) {
                if seen.insert(sub) {
                    parts.push((sub, weight_of(sub)));
                }
            }
        }
    }
    parts
}

/// Number of parts in the component's own structure, 1 for an atomic one.
fn weight_of(component: char) -> f32 {
    match kanji_structure(component) {
        Some(IdsNode::Group { children, .. }) => children.len() as f32,
        Some(IdsNode::Leaf(_)) | None => 1.0,
    }
}

/// Atomic components of a kanji: the first elements of
/// [`weighted_components`].
pub fn component_leaves(kanji: char) -> Vec<char> {
    weighted_components(kanji)
        .into_iter()
        .map(|(part, _)| part)
        .collect()
}

/// Characters of the leaves of a subtree, in reading order.
fn leaf_texts(node: &IdsNode) -> Vec<char> {
    match node {
        IdsNode::Leaf(text) => text.chars().collect(),
        IdsNode::Group { children, .. } => children.iter().flat_map(leaf_texts).collect(),
    }
}

/// Texts of the direct children of a node: a leaf gives its own text, a
/// nested group gives the leaves of that subtree.
pub fn direct_components(node: &IdsNode) -> Vec<String> {
    match node {
        IdsNode::Leaf(text) => vec![text.clone()],
        IdsNode::Group { children, .. } => children
            .iter()
            .flat_map(leaf_texts)
            .map(String::from)
            .collect(),
    }
}

/// Weighted Jaccard index of two component lists, in `0.0..=1.0`.
pub fn similarity_of(a: &[(char, f32)], b: &[(char, f32)]) -> f32 {
    let right: HashMap<char, f32> = b.iter().copied().collect();
    let sum = |list: &[(char, f32)]| -> f32 { list.iter().map(|(_, w)| w).sum() };
    let shared: f32 = a
        .iter()
        .filter_map(|(part, weight)| right.get(part).map(|other| weight.min(*other)))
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
    weighted_shared_ratio(&weighted_components(a), &weighted_components(b))
}

fn weighted_shared_ratio(a: &[(char, f32)], b: &[(char, f32)]) -> f32 {
    let right: HashMap<char, f32> = b.iter().copied().collect();
    let shared: f32 = a
        .iter()
        .filter(|(part, _)| right.contains_key(part))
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

/// Components that differ between two kanji: (only in the first, only in the
/// second), from the direct components of each structure. `None` when either
/// kanji has no structure or the two share every direct component.
pub fn distinguishing(a: char, b: char) -> Option<(Vec<String>, Vec<String>)> {
    let a_parts = kanji_structure(a).map(direct_components)?;
    let b_parts = kanji_structure(b).map(direct_components)?;
    let a_only: Vec<String> = a_parts
        .iter()
        .filter(|p| !b_parts.contains(p))
        .cloned()
        .collect();
    let b_only: Vec<String> = b_parts
        .iter()
        .filter(|p| !a_parts.contains(p))
        .cloned()
        .collect();
    if a_only.is_empty() && b_only.is_empty() {
        return None;
    }
    Some((a_only, b_only))
}

/// Weighted components of every kanji that has a structure. Built once
/// BOTH the kanji dictionary and the structure data are loaded: an
/// index built against either missing would stay empty for the whole
/// process (review round 1, uwuwu #3447), so until then an empty table
/// is returned and nothing is cached.
fn components_index() -> &'static HashMap<char, Vec<(char, f32)>> {
    static INDEX: OnceLock<HashMap<char, Vec<(char, f32)>>> = OnceLock::new();
    static EMPTY: std::sync::OnceLock<HashMap<char, Vec<(char, f32)>>> = OnceLock::new();
    if !crate::dictionary::kanji::is_kanji_loaded()
        || !crate::dictionary::kanji_structure::is_kanji_structure_loaded()
    {
        return EMPTY.get_or_init(HashMap::new);
    }
    INDEX.get_or_init(|| {
        get_all_kanji()
            .into_iter()
            .filter(|kanji| kanji_structure(*kanji).is_some())
            .map(|kanji| (kanji, weighted_components(kanji)))
            .collect::<HashMap<char, Vec<(char, f32)>>>()
    })
}

fn level_order(kanji: char) -> u8 {
    get_kanji_info(&kanji.to_string())
        .map(|info| info.jlpt().as_number())
        .unwrap_or(u8::MAX)
}

/// Kanji that share at least one component with `kanji`, most alike first.
/// Ties break by JLPT level (easier first), then by the character itself, so
/// the order is the same under every run. Empty for a kanji without a
/// structure.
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
    use crate::dictionary::kanji_structure::Layout;

    fn leaf(text: &str) -> IdsNode {
        IdsNode::Leaf(text.to_string())
    }

    fn parts(items: &[(char, f32)]) -> Vec<(char, f32)> {
        items.to_vec()
    }

    #[rstest::rstest]
    #[case::half_shared(
        parts(&[('扌', 1.0), ('寺', 2.0)]),
        parts(&[('彳', 1.0), ('寺', 2.0)]),
        0.5
    )]
    #[case::a_light_shared_component_scores_lower(
        parts(&[('扌', 1.0), ('寺', 2.0)]),
        parts(&[('扌', 1.0), ('夫', 2.0)]),
        0.2
    )]
    #[case::disjoint(parts(&[('日', 1.0)]), parts(&[('月', 1.0)]), 0.0)]
    #[case::one_side_empty(parts(&[]), parts(&[('月', 1.0)]), 0.0)]
    #[case::identical(parts(&[('日', 1.0)]), parts(&[('日', 1.0)]), 1.0)]
    fn similarity_of_is_the_weighted_jaccard_index(
        #[case] a: Vec<(char, f32)>,
        #[case] b: Vec<(char, f32)>,
        #[case] expected: f32,
    ) {
        assert!((similarity_of(&a, &b) - expected).abs() < 1e-6);
    }

    #[test]
    fn shared_ratio_is_the_share_of_the_lighter_kanji() {
        let mochi = parts(&[('扌', 1.0), ('寺', 2.0)]);
        let tai = parts(&[('彳', 1.0), ('寺', 2.0)]);
        let big = parts(&[('彳', 1.0), ('寺', 2.0), ('日', 2.0)]);

        assert!((weighted_shared_ratio(&mochi, &tai) - 2.0 / 3.0).abs() < 1e-6);
        assert!((weighted_shared_ratio(&mochi, &big) - 2.0 / 3.0).abs() < 1e-6);
        assert_eq!(weighted_shared_ratio(&mochi, &[]), 0.0);
    }

    #[test]
    fn direct_components_of_a_nested_group_lists_its_leaves() {
        let tree: IdsNode = IdsNode::Group {
            layout: Layout::LeftRight,
            children: vec![
                IdsNode::Group {
                    layout: Layout::TopBottom,
                    children: vec![leaf("言"), leaf("五")],
                },
                leaf("口"),
            ],
        };

        assert_eq!(direct_components(&tree), vec!["言", "五", "口"]);
        assert_eq!(direct_components(&leaf("口")), vec!["口"]);
    }

    #[test]
    fn structure_rules_on_the_corpus() {
        crate::corpus::real_dictionaries_or_skip!();
        crate::test_support::init_kanji_structures_from_cdn();
        if !crate::dictionary::kanji_structure::is_kanji_structure_loaded() {
            return;
        }
        for kanji in "持待特時語".chars() {
            assert!(kanji_structure(kanji).is_some(), "{kanji} has a structure");
        }

        // 持 = ⿰扌寺; 寺 is a kanji of the dictionary, so it stays whole
        assert_eq!(component_leaves('持'), vec!['扌', '寺']);
        assert_eq!(component_leaves('待'), vec!['彳', '寺']);
        assert!(
            (similarity('持', '待') - 0.5).abs() < 1e-6,
            "寺 carries half of either kanji"
        );
        assert!(
            (similarity('持', '扶') - 0.2).abs() < 1e-6,
            "扌 alone is a fifth"
        );
        assert!(
            (shared_ratio('持', '待') - 2.0 / 3.0).abs() < 1e-6,
            "two thirds of 持 are inside 待"
        );
        assert_eq!(
            component_leaves('人'),
            vec!['丿', '乀'],
            "人 decomposes into strokes"
        );
        let near = neighbours('持', 8);
        for look_alike in "待特時".chars() {
            assert!(
                near.contains(&look_alike),
                "{look_alike} is a neighbour of 持: {near:?}"
            );
        }
        let (a_only, b_only) = distinguishing('持', '待').expect("持 and 待 differ");
        assert_eq!(a_only, vec!["扌"]);
        assert_eq!(b_only, vec!["彳"]);
        // 一 is a leaf in the data: no record, no components, no neighbours
        assert!(component_leaves('一').is_empty(), "一 has no structure");
        assert!(neighbours('一', 4).is_empty(), "一 has no neighbours");
    }
}
