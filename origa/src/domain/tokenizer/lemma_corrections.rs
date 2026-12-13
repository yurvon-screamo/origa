//! Homograph lemma corrections (uwuwu#2377): re-selection of a gated
//! token's lemma from the n-best lattice. Moved out of `mod.rs` so the
//! tokenizer root stays below the file-complexity smell threshold.

use super::{TokenInfo, token_to_token_info};

/// Homograph lemma corrections (uwuwu#2377): surfaces whose past-tense form
/// is shared by two verb lemmas and where Sudachi's best lattice path picks
/// the wrong one in a specific preceding-particle context. Each row flips
/// the lemma to `flip_lemma` when the token immediately before the gated
/// surface is one of `flip_particles`. Proven on the live corpus only:
///
/// - `行っ`: flip `行う` -> `行く` after は/が/も/で (私も行った, 自転車で
///   行った); after object `を` the best lemma `行う` stays (作業を行った).
/// - `通っ`: flip `通う` -> `通る` after で (名で通っていた, 呼び名で
///   通っている); after に/へ the best lemma stands (小学校に通った).
///   に is ambiguous in the corpus (試験に通った also keeps the best-path
///   lemma), so no preceding-token rule separates the two — accepted.
///
/// The flip fires only when the best path's lemma is `lemma_best` and the
/// preceding token is in `flip_particles`; contexts outside the flip set
/// (for `行っ`: object `を`) keep the best lemma by construction, and a
/// best lemma that is already the flip target (or a third lemma of the
/// surface, e.g. 遣る) never reaches `segment_nbest`.
///
/// Candidates without a corpus example of the flipped direction (断っ,
/// 放っ, 勝っ, 欲し, 降り) deliberately stay out of the table.
struct LemmaCorrection {
    surface: &'static str,
    lemma_best: &'static str,
    flip_lemma: &'static str,
    flip_particles: &'static [&'static str],
}

const LEMMA_CORRECTIONS: &[LemmaCorrection] = &[
    LemmaCorrection {
        surface: "行っ",
        lemma_best: "行う",
        flip_lemma: "行く",
        flip_particles: &["は", "が", "も", "で"],
    },
    LemmaCorrection {
        surface: "通っ",
        lemma_best: "通う",
        flip_lemma: "通る",
        flip_particles: &["で"],
    },
];

const LEMMA_CORRECTION_NBEST: usize = 8;

/// Convert best-path lindera tokens to `TokenInfo`, patching gated tokens
/// with the re-selected lemma's base/phonological forms. POS and all other
/// tokens stay with the best path.
pub(super) fn convert_tokens<'a>(
    segmenter: &lindera::segmenter::Segmenter,
    segment: &'a str,
    tokens: &mut [lindera::token::Token<'a>],
) -> Vec<TokenInfo> {
    let corrections = gated_lemma_corrections(segmenter, segment, tokens);
    tokens
        .iter_mut()
        .enumerate()
        .map(|(index, token)| {
            let mut info = token_to_token_info(token);
            if let Some(alt) = corrections.get(&index) {
                info.orthographic_base_form = alt.orthographic_base_form.clone();
                info.phonological_base_form = alt.phonological_base_form.clone();
                info.phonological_surface_form = alt.phonological_surface_form.clone();
            }
            info
        })
        .collect()
}

/// Lemma re-selection for gated homograph surfaces (uwuwu#2377). The gate
/// scans only the best path's surfaces, so `segment_nbest` runs solely on
/// segments that contain a table surface — never on the hot WASM path for
/// ordinary text. An alternative path is accepted only when its surface
/// sequence is identical to the best path's; from it, just the gated token's
/// base/phonological forms are taken (POS and all other tokens stay with the
/// best path). `unique=false` is required: unique mode collapses paths with
/// identical boundaries and POS, which would hide the same-POS alternative.
fn gated_lemma_corrections<'a>(
    segmenter: &lindera::segmenter::Segmenter,
    segment: &'a str,
    tokens: &mut [lindera::token::Token<'a>],
) -> std::collections::HashMap<usize, TokenInfo> {
    let mut corrections = std::collections::HashMap::new();
    let best_surfaces: Vec<String> = tokens.iter().map(|t| t.surface.to_string()).collect();
    let needed = flip_targets(tokens, &best_surfaces);
    if needed.is_empty() {
        return corrections;
    }

    let Ok(mut paths) =
        segmenter.segment_nbest(segment.into(), LEMMA_CORRECTION_NBEST, false, None)
    else {
        return corrections;
    };
    for (index, rule) in needed {
        if let Some(info) = alternative_token_info(&mut paths, index, rule, &best_surfaces) {
            corrections.insert(index, info);
        }
    }
    corrections
}

/// Gated token positions whose best lemma and preceding surface flip the lemma.
fn flip_targets<'a>(
    tokens: &mut [lindera::token::Token<'a>],
    best_surfaces: &[String],
) -> Vec<(usize, &'static LemmaCorrection)> {
    let mut needed = Vec::new();
    for (index, token) in tokens.iter_mut().enumerate() {
        let Some(rule) = LEMMA_CORRECTIONS
            .iter()
            .find(|r| r.surface == token.surface.as_ref())
        else {
            continue;
        };
        let Some(prev) = index.checked_sub(1).map(|p| best_surfaces[p].as_str()) else {
            continue;
        };
        if normalized_lemma(token) != rule.lemma_best {
            continue;
        }
        if rule.flip_particles.contains(&prev) {
            needed.push((index, rule));
        }
    }
    needed
}

/// First n-best path with the best path's surface sequence whose token at
/// `index` carries the rule's flip lemma, converted to `TokenInfo`.
fn alternative_token_info<'a>(
    paths: &mut [(Vec<lindera::token::Token<'a>>, i64)],
    index: usize,
    rule: &LemmaCorrection,
    best_surfaces: &[String],
) -> Option<TokenInfo> {
    for (path, _cost) in paths.iter_mut() {
        if !surfaces_match(path, best_surfaces) {
            continue;
        }
        let alt_token = &mut path[index];
        if normalized_lemma(alt_token) == rule.flip_lemma {
            return Some(token_to_token_info(alt_token));
        }
    }
    None
}

fn surfaces_match<'a>(path: &[lindera::token::Token<'a>], best_surfaces: &[String]) -> bool {
    path.len() == best_surfaces.len()
        && path
            .iter()
            .zip(best_surfaces.iter())
            .all(|(t, s)| t.surface.as_ref() == s.as_str())
}

fn normalized_lemma(token: &mut lindera::token::Token<'_>) -> String {
    let normalized = token.get("normalized_form").unwrap_or_default();
    if normalized == "*" || normalized.is_empty() {
        token.surface.to_string()
    } else {
        normalized.to_string()
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::super::{PartOfSpeech, TokenInfo, tokenize_text};

    fn gated_token(text: &str, surface: &str) -> TokenInfo {
        let tokens = tokenize_text(text).unwrap();
        tokens
            .into_iter()
            .find(|t| t.orthographic_surface_form() == surface)
            .unwrap_or_else(|| panic!("token {surface} missing in {text}"))
    }

    fn assert_gated(text: &str, surface: &str, lemma: &str, reading: &str) {
        let token = gated_token(text, surface);
        assert_eq!(token.orthographic_base_form(), lemma, "text: {text}");
        assert_eq!(token.phonological_surface_form(), reading, "text: {text}");
        assert_eq!(token.part_of_speech(), &PartOfSpeech::Verb, "text: {text}");
    }

    #[rstest]
    #[case::watashi_mo("私も行った。")]
    #[case::watashi_ga("私が行った。")]
    #[case::futari_de("二人で行った。")]
    fn itta_token_after_subject_particle_has_iku_lemma(#[case] text: &str) {
        crate::corpus::real_dictionaries_or_skip!();

        assert_gated(text, "行っ", "行く", "イッ");
    }

    #[rstest]
    #[case::sagyou_wo("作業を行った。")]
    #[case::shigoto_wo("仕事を行った。")]
    fn itta_token_after_object_particle_keeps_okonau_lemma(#[case] text: &str) {
        crate::corpus::real_dictionaries_or_skip!();

        assert_gated(text, "行っ", "行う", "オコナッ");
    }

    #[rstest]
    #[case::gakkou_ni("学校に行った。")]
    #[case::bare_start("行った。")]
    fn itta_token_in_default_context_keeps_best_lemma(#[case] text: &str) {
        crate::corpus::real_dictionaries_or_skip!();

        assert_gated(text, "行っ", "行く", "イッ");
    }

    fn gated_tokens(text: &str, surface: &str) -> Vec<TokenInfo> {
        tokenize_text(text)
            .unwrap()
            .into_iter()
            .filter(|t| t.orthographic_surface_form() == surface)
            .collect()
    }

    fn assert_all_gated(text: &str, surface: &str, lemma: &str, reading: &str, expected: usize) {
        let tokens = gated_tokens(text, surface);
        assert_eq!(tokens.len(), expected, "text: {text}");
        for token in &tokens {
            assert_eq!(token.orthographic_base_form(), lemma, "text: {text}");
            assert_eq!(token.phonological_surface_form(), reading, "text: {text}");
            assert_eq!(token.part_of_speech(), &PartOfSpeech::Verb, "text: {text}");
        }
        let surfaces: String = tokenize_text(text)
            .unwrap()
            .iter()
            .map(|t| t.orthographic_surface_form())
            .collect();
        assert_eq!(surfaces, text, "surface sequence must stay intact: {text}");
    }

    #[test]
    fn itta_tokens_both_flip_when_gated_surface_repeats_in_one_sentence() {
        // Arrange
        crate::corpus::real_dictionaries_or_skip!();
        let text = "私も行ったし、彼も行った。";

        // Act & Assert
        assert_all_gated(text, "行っ", "行く", "イッ", 2);
    }

    #[test]
    fn gated_tokens_of_both_correction_rows_flip_in_one_sentence() {
        // Arrange
        crate::corpus::real_dictionaries_or_skip!();
        let text = "彼はジョニーという名で通っていたし、私も行った。";

        // Act & Assert
        assert_all_gated(text, "通っ", "通る", "トオッ", 1);
        assert_all_gated(text, "行っ", "行く", "イッ", 1);
    }

    #[rstest]
    #[case::yobina_de("この先生は「おじさん」という呼び名で通っている。", "通る", "トオッ")]
    #[case::na_de("彼はジョニーという名で通っていた。", "通る", "トオッ")]
    fn totta_token_after_name_de_has_tooru_lemma(
        #[case] text: &str,
        #[case] lemma: &str,
        #[case] reading: &str,
    ) {
        crate::corpus::real_dictionaries_or_skip!();

        assert_gated(text, "通っ", lemma, reading);
    }

    #[rstest]
    #[case::shougakkou_ni("私は名古屋の小学校に通った。", "通う", "カヨッ")]
    #[case::dourou_wo("彼は高速道路を通ってやってきた。", "通る", "トオッ")]
    fn totta_token_outside_name_de_keeps_best_lemma(
        #[case] text: &str,
        #[case] lemma: &str,
        #[case] reading: &str,
    ) {
        crate::corpus::real_dictionaries_or_skip!();

        assert_gated(text, "通っ", lemma, reading);
    }
}
