//! Kanji structure (decomposition) dictionary: `dictionary/kanji_ids.json`,
//! built by `scripts/build_kanji_ids.py` from Wikidata P5753 «ideographic
//! description sequence» (CC0, Wikidata:Licensing). One kanji → one IDS
//! string, the shortest recorded sequence.
//!
//! The IDS parser here is the data layer: it turns a string into a tree of
//! layout groups and leaves. Learning rules over the tree (neighbours,
//! similarity) live in `domain::knowledge::kanji_structure`.

use std::{collections::HashMap, sync::OnceLock};

use crate::domain::OrigaError;

static KANJI_STRUCTURES: OnceLock<HashMap<char, IdsNode>> = OnceLock::new();

/// Spatial layout of an IDS group. The IDS operator is the first character
/// of a group; for the surround layouts the first child is the enclosing part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Layout {
    LeftRight,
    TopBottom,
    LeftToRight,
    TopToBottom,
    Surround,
    SurroundFromAbove,
    SurroundFromBelow,
    SurroundFromLeft,
    SurroundFromUpperLeft,
    SurroundFromUpperRight,
    SurroundFromLowerLeft,
    Overlaid,
}

/// A parsed ideographic description sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdsNode {
    /// A component the sequence does not decompose further: a character or
    /// a stroke placeholder.
    Leaf(String),
    Group {
        layout: Layout,
        children: Vec<IdsNode>,
    },
}

pub fn init_kanji_structures(json: &str) -> Result<(), OrigaError> {
    if is_kanji_structure_loaded() {
        return Ok(());
    }
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| OrigaError::KradfileError {
            reason: format!("Failed to parse kanji_ids.json: {e}"),
        })?;
    KANJI_STRUCTURES.set(parse_structures(&value)?).ok();
    Ok(())
}

/// `{"ids": {"持": "⿰扌寺", ...}}` → parsed trees. A key that is not one
/// character, a record that does not parse and a record that is a bare leaf
/// are dropped: the kanji then has no structure.
fn parse_structures(value: &serde_json::Value) -> Result<HashMap<char, IdsNode>, OrigaError> {
    let Some(ids) = value.get("ids").and_then(|v| v.as_object()) else {
        return Err(OrigaError::KradfileError {
            reason: "kanji_ids.json has no \"ids\" object".to_string(),
        });
    };
    let mut trees = HashMap::with_capacity(ids.len());
    let mut dropped: Vec<String> = Vec::new();
    for (kanji, ids) in ids {
        let key: Vec<char> = kanji.chars().collect();
        let Some(sequence) = ids.as_str() else {
            continue;
        };
        if let [ch] = key[..] {
            if let Some(tree @ IdsNode::Group { .. }) = parse_ids(sequence) {
                trees.insert(ch, tree);
            } else {
                dropped.push(kanji.clone());
            }
        }
    }
    // The builder script writes well-formed records only (it runs the same
    // arity rule); a record dropped here is a corpus or client drift, so
    // it is named out loud instead of vanishing (uwuwu #3447 review).
    if !dropped.is_empty() {
        tracing::warn!(
            dropped = dropped.len(),
            loaded = trees.len(),
            kanji = dropped.concat(),
            "kanji_ids.json: records the IDS parser rejected"
        );
    }
    Ok(trees)
}

pub fn is_kanji_structure_loaded() -> bool {
    KANJI_STRUCTURES.get().is_some()
}

/// Parsed structure of a kanji. `None`: no record in the data, or the
/// record is not a decomposition (the kanji is itself a leaf).
pub fn kanji_structure(kanji: char) -> Option<&'static IdsNode> {
    KANJI_STRUCTURES.get().and_then(|trees| trees.get(&kanji))
}

/// Whether `ch` is an ideographic description operator.
pub fn is_ids_operator(ch: char) -> bool {
    layout_of(ch).is_some()
}

/// Parse an IDS string. `None` on a wrong arity or trailing characters.
pub fn parse_ids(ids: &str) -> Option<IdsNode> {
    let mut chars: Vec<char> = ids.chars().collect();
    let node = parse_node(&mut chars)?;
    chars.is_empty().then_some(node)
}

/// IDS operator → (layout, arity). The canonical operators are
/// U+2FF0..U+2FFB; the full-width compatibility forms U+FF3B..U+FF45 and
/// U+FF5B share their layout.
fn layout_of(ch: char) -> Option<(Layout, usize)> {
    use Layout::*;
    let canonical = match ch as u32 {
        0x2FF0..=0x2FFB => ch as u32,
        0xFF3B..=0xFF45 => ch as u32 - 0xFF3B + 0x2FF0,
        0xFF5B => 0x2FFB,
        _ => return None,
    };
    let three = matches!(canonical, 0x2FF2 | 0x2FF3);
    let layout = match canonical {
        0x2FF0 => LeftRight,
        0x2FF1 => TopBottom,
        0x2FF2 => LeftToRight,
        0x2FF3 => TopToBottom,
        0x2FF4 => Surround,
        0x2FF5 => SurroundFromAbove,
        0x2FF6 => SurroundFromBelow,
        0x2FF7 => SurroundFromLeft,
        0x2FF8 => SurroundFromUpperLeft,
        0x2FF9 => SurroundFromUpperRight,
        0x2FFA => SurroundFromLowerLeft,
        _ => Overlaid,
    };
    Some((layout, if three { 3 } else { 2 }))
}

fn parse_node(chars: &mut Vec<char>) -> Option<IdsNode> {
    let head = *chars.first()?;
    let Some((layout, arity)) = layout_of(head) else {
        return Some(IdsNode::Leaf(chars.remove(0).to_string()));
    };
    chars.remove(0);
    let mut children = Vec::with_capacity(arity);
    for _ in 0..arity {
        children.push(parse_node(chars)?);
    }
    Some(IdsNode::Group { layout, children })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_group(ids: &str) -> (Layout, Vec<IdsNode>) {
        match parse_ids(ids) {
            Some(IdsNode::Group { layout, children }) => (layout, children),
            other => panic!("{ids} must parse into a group, got {other:?}"),
        }
    }

    fn leaf(text: &str) -> IdsNode {
        IdsNode::Leaf(text.to_string())
    }

    #[rstest::rstest]
    #[case::left_right("⿰扌寺", Layout::LeftRight)]
    #[case::top_bottom("⿱土寸", Layout::TopBottom)]
    #[case::three_side_by_side("⿲王白王", Layout::LeftToRight)]
    #[case::three_stacked("⿳一亅火", Layout::TopToBottom)]
    #[case::surround("⿴囗玉", Layout::Surround)]
    #[case::surround_from_above("⿵冖又", Layout::SurroundFromAbove)]
    #[case::surround_from_below("⿶一火", Layout::SurroundFromBelow)]
    #[case::surround_from_left("⿷尸古", Layout::SurroundFromLeft)]
    #[case::surround_from_upper_left("⿸广书", Layout::SurroundFromUpperLeft)]
    #[case::surround_from_upper_right("⿹气又", Layout::SurroundFromUpperRight)]
    #[case::surround_from_lower_left("⿺走丁", Layout::SurroundFromLowerLeft)]
    #[case::overlaid("⿻人人", Layout::Overlaid)]
    fn parse_ids_reads_every_operator_with_its_layout(#[case] ids: &str, #[case] layout: Layout) {
        let (seen, children) = parse_group(ids);

        assert_eq!(seen, layout);
        assert_eq!(
            children.len(),
            ids.chars()
                .next()
                .map(|op| layout_of(op).map(|(_, n)| n).unwrap())
                .unwrap(),
            "every child of the operator is parsed"
        );
    }

    #[test]
    fn parse_ids_reads_nested_groups_in_reading_order() {
        let (_, children) = parse_group("⿰⿱土寸日");

        assert_eq!(children, vec![parse_ids("⿱土寸").unwrap(), leaf("日")]);
    }

    #[test]
    fn parse_ids_accepts_the_full_width_compatibility_operators() {
        let (layout, _) = parse_group("\u{FF3B}扌寺");

        assert_eq!(layout, Layout::LeftRight);
    }

    #[rstest::rstest]
    #[case::missing_operand("⿰扌")]
    #[case::trailing_leaf("⿰扌寺余")]
    #[case::three_with_two_operands("⿲王白")]
    fn parse_ids_rejects_a_malformed_sequence(#[case] ids: &str) {
        assert_eq!(parse_ids(ids), None, "{ids} is not a sequence");
    }

    #[test]
    fn parse_structures_keeps_decompositions_and_drops_leaf_records() {
        let json = r#"{"ids":{"持":"⿰扌寺","人":"人","語":"⿰⿱言五口","壊":"⿰⿱壴"}}"#;

        let trees = parse_structures(&serde_json::from_str(json).unwrap()).unwrap();

        assert_eq!(trees.get(&'持'), Some(&parse_ids("⿰扌寺").unwrap()));
        assert_eq!(trees.get(&'人'), None, "a leaf record is not a structure");
        assert_eq!(trees.get(&'語'), Some(&parse_ids("⿰⿱言五口").unwrap()));
        assert_eq!(trees.get(&'壊'), None, "an unparseable record is dropped");
    }
}
