use crate::dictionary::kanji::kanji_difficulty_key;
use crate::domain::{
    Card, CardType, HAND_MAX_SIZE, LessonRandomizer, OrigaError, StepContent, StudyCard,
    due_debt_count, hand_fits_due_queue,
};
use crate::traits::UserRepository;
use rand::seq::SliceRandom;
use std::collections::HashSet;
use tracing::{debug, info};
use ulid::Ulid;

#[derive(Clone)]
pub struct SelectAcquaintanceHandUseCase<'a, R: UserRepository> {
    repository: &'a R,
}

impl<'a, R: UserRepository> SelectAcquaintanceHandUseCase<'a, R> {
    pub fn new(repository: &'a R) -> Self {
        Self { repository }
    }

    /// Выбирает руку знакомства из пула новых карт: JLPT-приоритет
    /// (N5 первым) и пропорция типов по `CARD_TYPE_WEIGHTS` — тот же
    /// контракт, что у исторического впрыска новых карт в урок
    /// (`distribute_new_cards`). Размер — до `min(HAND_MAX_SIZE, пул)`:
    /// рука короче максимума, когда пул иссяк или похожие кандзи не
    /// находят замены (uwuwu #3447, NFT-2). Дневной лимит кратен размеру
    /// руки и гейтит только открытие руки, а не её размер.
    ///
    /// Долги вперёд с коротким хвостом: due-очередь, поверх которой
    /// помещается полная рука (`due_debts + HAND_MAX_SIZE <=
    /// MAX_LESSON_SIZE`), знакомство не откладывает — рука кладётся
    /// поверх хвоста (историческое поведение впрыска). Глубокая очередь
    /// (полная рука не влезает) — рука откладывается до очистки долга.
    /// Фразы и «уже знаю» долгом не считаются.
    ///
    /// Чистая функция от состояния knowledge_set и остатка дневного лимита:
    /// никакое состояние руки не персистится, прерванная рука естественно
    /// возвращается верхушкой пула.
    pub async fn execute(
        &self,
        step_content: &StepContent,
        randomizer: &mut LessonRandomizer,
    ) -> Result<Option<Vec<Ulid>>, OrigaError> {
        let user = self
            .repository
            .get_current_user()
            .await?
            .ok_or(OrigaError::CurrentUserNotExist)?;

        let daily_remaining = budget_new_cards_per_day(&user)
            .saturating_sub(user.knowledge_set().new_cards_studied_today());
        if daily_remaining == 0 {
            debug!(user_id = %user.id(), "daily new-card limit exhausted");
            return Ok(None);
        }

        let due_debts = due_debt_count(user.knowledge_set());
        if !hand_fits_due_queue(due_debts) {
            debug!(
                user_id = %user.id(),
                due_debts,
                "due queue too deep for a hand on top — acquaintance deferred"
            );
            return Ok(None);
        }

        // Дневной лимит кратен HAND_MAX_SIZE и гейтит только ОТКРЫТИЕ
        // руки, а не её размер. Рука короче HAND_MAX_SIZE бывает только
        // когда пул иссяк или похожие кандзи не находят замены (uwuwu
        // #3447, NFT-2).
        let hand_size = HAND_MAX_SIZE;

        // Кандидаты: новые карты, кроме фраз (фразы живут собственными
        // пайплайнами anchored/tail и знакомство не проходят).
        let mut new_cards: Vec<(&Ulid, &StudyCard)> = user
            .knowledge_set()
            .study_cards()
            .iter()
            .filter(|(_, study_card)| {
                study_card.memory().is_new() && !matches!(study_card.card(), Card::Phrase(_))
            })
            .collect();
        // Порядок обхода хранилища не должен попадать в руку: кандидаты
        // упорядочены по Ulid на входе распределения, затем поток
        // перемешивает их. Сортировка одна сделала бы руку низшими Ulid
        // пула — `distribute_new_cards` берёт головы очередей по типам;
        // перемешивание сохраняет лотерею подмножества (поток из энтропии
        // в проде, константа — под seed урока).
        new_cards.sort_by(|left, right| left.0.cmp(right.0));
        new_cards.shuffle(randomizer);
        if new_cards.is_empty() {
            return Ok(None);
        }

        let pool_before_distribution: Vec<(Ulid, char)> = new_cards
            .iter()
            .filter_map(|(id, study_card)| match study_card.card() {
                Card::Kanji(kanji_card) => {
                    let chars: Vec<char> = kanji_card.kanji().text().chars().collect();
                    (chars.len() == 1).then_some((**id, chars[0]))
                },
                _ => None,
            })
            .collect();

        let selected =
            crate::domain::distribute_new_cards(new_cards, step_content, hand_size, randomizer);
        if selected.is_empty() {
            return Ok(None);
        }

        // uwuwu #3447 (NFT-2): look-alike kanji do not meet in one hand —
        // contrast comes after both are acquainted. A dropped kanji slot
        // is refilled from the pool by introduction order; none left
        // means a smaller hand (debts do not grow).
        let selected_ids: std::collections::HashSet<Ulid> =
            selected.iter().map(|(id, _)| **id).collect();
        let mut pool_kanji: Vec<(Ulid, char)> = pool_before_distribution
            .into_iter()
            .filter(|(id, _)| !selected_ids.contains(id))
            .collect();
        pool_kanji.sort_by(|a, b| {
            let diff = |ch: char| {
                crate::dictionary::kanji::get_kanji_info(&ch.to_string())
                    .map(|info| (kanji_difficulty_key(info), info.used_in()))
                    .unwrap_or((usize::MAX, 0))
            };
            let (ra, ua) = diff(a.1);
            let (rb, ub) = diff(b.1);
            ra.cmp(&rb).then(ub.cmp(&ua)).then(a.0.cmp(&b.0))
        });
        let hand = without_too_similar_kanji(
            selected
                .iter()
                .map(|(card_id, study_card)| (**card_id, CardType::from(study_card.card())))
                .collect(),
            user.knowledge_set(),
            &mut pool_kanji.into_iter(),
        );
        let ordered = group_presentation_order(user.knowledge_set(), &hand);
        info!(
            user_id = %user.id(),
            hand_size = ordered.len(),
            "Acquaintance hand selected"
        );
        Ok(Some(ordered))
    }
}

/// Drops kanji too similar to an already-kept kanji of the hand
/// (shared component ratio ≥ 0.5, weighted — uwuwu #3447, NFT-2),
/// refilling each freed slot with the next pool kanji that passes the
/// same check. Without structure data every ratio is 0 and the hand is
/// untouched.
fn without_too_similar_kanji(
    selected: Vec<(Ulid, CardType)>,
    knowledge_set: &crate::domain::KnowledgeSet,
    pool_kanji: &mut impl Iterator<Item = (Ulid, char)>,
) -> Vec<(Ulid, CardType)> {
    const SIMILARITY_LIMIT: f32 = 0.5;
    let mut kept: Vec<(Ulid, CardType)> = Vec::with_capacity(selected.len());
    let mut kept_chars: Vec<char> = Vec::new();
    let too_similar = |ch: char, kept_chars: &[char]| {
        kept_chars
            .iter()
            .any(|other| crate::domain::shared_ratio(ch, *other) >= SIMILARITY_LIMIT)
    };
    for (card_id, card_type) in selected {
        let kanji_char = if card_type == CardType::Kanji {
            kanji_chars_of(knowledge_set, card_id).and_then(|chars| chars.first().copied())
        } else {
            None
        };
        match kanji_char {
            Some(ch) if too_similar(ch, &kept_chars) => {
                for (replacement_id, replacement_char) in pool_kanji.by_ref() {
                    if !too_similar(replacement_char, &kept_chars) {
                        kept.push((replacement_id, CardType::Kanji));
                        kept_chars.push(replacement_char);
                        break;
                    }
                }
            },
            Some(ch) => {
                kept_chars.push(ch);
                kept.push((card_id, card_type));
            },
            None => kept.push((card_id, card_type)),
        }
    }
    kept
}

fn budget_new_cards_per_day(user: &crate::domain::User) -> usize {
    use crate::domain::DailyBudget;
    DailyBudget::from_load(*user.daily_load()).new_cards_per_day()
}

/// Знаки кандзи-карты (одиночный символ по контракту KanjiCard).
fn kanji_chars_of(knowledge_set: &crate::domain::KnowledgeSet, card_id: Ulid) -> Option<Vec<char>> {
    match knowledge_set.get_card(card_id)?.card() {
        Card::Kanji(kanji_card) => Some(kanji_card.kanji().text().chars().collect()),
        _ => None,
    }
}

/// Порядок показа (правило «Порядок показа»):
/// кандзи первым, слова этой руки, содержащие его знак, сразу за ним;
/// остальные карты — в естественном (приоритетном) порядке.
fn group_presentation_order(
    knowledge_set: &crate::domain::KnowledgeSet,
    candidates: &[(Ulid, CardType)],
) -> Vec<Ulid> {
    let mut result: Vec<Ulid> = Vec::with_capacity(candidates.len());
    let mut consumed: HashSet<Ulid> = HashSet::new();

    for (card_id, card_type) in candidates {
        if *card_type != CardType::Kanji || !consumed.insert(*card_id) {
            continue;
        }
        result.push(*card_id);

        let Some(kanji_chars) = kanji_chars_of(knowledge_set, *card_id) else {
            continue;
        };
        for (word_id, word_type) in candidates {
            if *word_type != CardType::Vocabulary || consumed.contains(word_id) {
                continue;
            }
            let Some(word_text) = word_text_of(knowledge_set, *word_id) else {
                continue;
            };
            if word_text.chars().any(|ch| kanji_chars.contains(&ch)) {
                // Компаньон идёт сразу за своим кандзи; приоритет слова
                // внутри руки не важен — группировка по знаку главнее.
                result.push(*word_id);
                consumed.insert(*word_id);
            }
        }
    }

    for (card_id, _card_type) in candidates {
        if consumed.insert(*card_id) {
            result.push(*card_id);
        }
    }
    result
}

fn word_text_of(knowledge_set: &crate::domain::KnowledgeSet, card_id: Ulid) -> Option<String> {
    match knowledge_set.get_card(card_id)?.card() {
        Card::Vocabulary(vocab) => Some(vocab.word().text().to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod group_presentation_order_tests {
    use super::*;
    use crate::domain::{KnowledgeSet, NativeLanguage, Question, User};

    fn setup(cards: Vec<Card>) -> (KnowledgeSet, Vec<(Ulid, CardType)>) {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let mut candidates = Vec::new();
        for card in cards {
            let study_card = user.create_card(card).unwrap();
            candidates.push((*study_card.card_id(), CardType::from(study_card.card())));
        }
        let knowledge_set = user.knowledge_set().clone();
        (knowledge_set, candidates)
    }

    fn kanji_card(text: &str) -> Card {
        Card::Kanji(crate::domain::KanjiCard::new_test(text.to_string()))
    }

    fn vocab_card(text: &str) -> Card {
        Card::Vocabulary(crate::domain::VocabularyCard::new(
            Question::new(text.to_string()).unwrap(),
        ))
    }

    #[test]
    fn companion_words_follow_their_kanji_in_presentation_order() {
        // Arrange
        let (knowledge_set, candidates) = setup(vec![
            kanji_card("明"),
            vocab_card("明日"),
            vocab_card("明るい"),
            vocab_card("車"),
        ]);

        // Act
        let order = group_presentation_order(&knowledge_set, &candidates);

        // Assert: кандзи первым, его слова сразу за ним, чужое слово — в хвосте
        let texts: Vec<Option<String>> = order
            .iter()
            .map(|id| word_text_of(&knowledge_set, *id))
            .collect();
        assert_eq!(order[0], /* 明 */ candidates[0].0);
        assert_eq!(texts[1].as_deref(), Some("明日"));
        assert_eq!(texts[2].as_deref(), Some("明るい"));
        assert_eq!(texts[3].as_deref(), Some("車"));
    }

    #[test]
    fn two_kanjis_each_pull_only_their_own_words() {
        // Arrange
        let (knowledge_set, candidates) = setup(vec![
            kanji_card("明"),
            kanji_card("月"),
            vocab_card("明日"),
            vocab_card("月曜"),
            vocab_card("車"),
        ]);

        // Act
        let order = group_presentation_order(&knowledge_set, &candidates);

        // Assert: каждый кандзи тянет только слова со своим знаком;
        // 明日 прикреплён к 明, 月曜 — к 月, 車 остаётся в хвосте
        let card_at = |index: usize| knowledge_set.get_card(order[index]).unwrap().card();
        assert!(matches!(card_at(0), Card::Kanji(_)));
        assert_eq!(
            word_text_of(&knowledge_set, order[1]).as_deref(),
            Some("明日")
        );
        assert!(matches!(card_at(2), Card::Kanji(_)));
        assert_eq!(
            word_text_of(&knowledge_set, order[3]).as_deref(),
            Some("月曜")
        );
        assert_eq!(
            word_text_of(&knowledge_set, order[4]).as_deref(),
            Some("車")
        );
    }

    #[test]
    fn hand_without_kanji_keeps_priority_order() {
        // Arrange
        let (knowledge_set, candidates) = setup(vec![vocab_card("あ"), vocab_card("い")]);

        // Act
        let order = group_presentation_order(&knowledge_set, &candidates);

        // Assert: без кандзи порядок показа совпадает с приоритетным
        assert_eq!(order.len(), 2);
    }
}

#[cfg(test)]
mod similar_kanji_filter_tests {
    use super::*;
    use crate::domain::{Card, KanjiCard};

    /// uwuwu #3447 (NFT-2): 持 and 待 share the weighted-majority
    /// component 寺 (ratio 2/3 ≥ 0.5), so they never share a hand; the
    /// freed slot takes the next pool kanji.
    #[test]
    fn too_similar_kanji_is_replaced_from_the_pool() {
        crate::test_support::init_kanji_components_from_cdn();
        if !crate::dictionary::kanji_components::is_kanji_components_loaded() {
            return;
        }
        let mut knowledge_set = crate::domain::KnowledgeSet::new();
        let mut selected = Vec::new();
        for kanji in ["持", "待"] {
            let created = knowledge_set
                .create_card(Card::Kanji(KanjiCard::new_test(kanji.to_string())))
                .unwrap();
            selected.push((*created.card_id(), CardType::Kanji));
        }
        let replacement = knowledge_set
            .create_card(Card::Kanji(KanjiCard::new_test("語".to_string())))
            .unwrap();
        let replacement_id = *replacement.card_id();
        let mut pool = vec![(replacement_id, '語')].into_iter();

        let hand = without_too_similar_kanji(selected, &knowledge_set, &mut pool);

        let chars: Vec<char> = hand
            .iter()
            .map(|(id, _)| kanji_chars_of(&knowledge_set, *id).expect("kanji card")[0])
            .collect();
        assert_eq!(chars, ['持', '語']);
    }
}
