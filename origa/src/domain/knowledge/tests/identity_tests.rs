//! Identity-family tests that keep `knowledge/tests.rs` at its baseline
//! size (uwuwu#1865): the file already sits over the qlty budget, and these
//! cases cover the creation, companion and example rules.

use super::*;

mod companion_family {
    use super::*;

    /// Одна проверенная семья — одна карта: канон не заводится рядом с
    /// уже лежащим вариантом (uwuwu#1865 снял исключение #1759, которое и
    /// было путём второго члена пары).
    #[test]
    fn create_card_rejects_the_canonical_next_to_an_existing_variant() {
        // Arrange
        let mut knowledge_set = KnowledgeSet::new();
        knowledge_set
            .study_cards
            .insert(ulid::Ulid::new(), StudyCard::new(create_vocab_card("祭り")));

        // Act
        let canonical = knowledge_set.create_card(create_vocab_card("祭"));

        // Assert
        assert!(matches!(canonical, Err(OrigaError::DuplicateCard { .. })));
    }

    #[test]
    fn create_card_rejects_a_variant_next_to_an_existing_canonical() {
        // Arrange
        let mut knowledge_set = KnowledgeSet::new();
        knowledge_set
            .study_cards
            .insert(ulid::Ulid::new(), StudyCard::new(create_vocab_card("青い")));

        // Act
        let base = knowledge_set.create_card(create_vocab_card("青"));

        // Assert
        assert!(matches!(base, Err(OrigaError::DuplicateCard { .. })));
    }

    /// Компаньоны берут одну поверхность на семью: い-форма не дублирует
    /// основу, а другие слова кандзи остаются.
    #[rstest::rstest]
    #[case::shiro("白", &["白い", "面白い", "白髪"])]
    #[case::kuro("黒", &["黒板", "黒い", "真っ黒"])]
    #[case::ao("青", &["青年", "青い", "真っ青"])]
    #[case::ki("黄", &["黄金", "黄色"])]
    #[case::yowai("弱", &["弱い", "弱点", "弱まる"])]
    #[case::netsu("熱", &["熱中", "熱い"])]
    #[case::maru("丸", &["丸い", "丸々", "丸める"])]
    fn companions_take_one_surface_per_identity_family(
        #[case] kanji: &str,
        #[case] expected: &[&str],
    ) {
        real_dictionaries_or_skip!();

        let mut knowledge_set = KnowledgeSet::new();
        let created = knowledge_set.create_companion_vocab_cards(kanji, &NativeLanguage::Russian);
        let words: Vec<&str> = created
            .iter()
            .filter_map(|card| match card.card() {
                Card::Vocabulary(vocab) => Some(vocab.word().text()),
                _ => None,
            })
            .collect();

        assert_eq!(words, expected);
        let mut keys = HashSet::new();
        for word in &words {
            assert!(
                keys.insert(word_key(word).as_str().to_string()),
                "family repeated by companion {word}"
            );
        }
    }

    /// Контроль: у 長 независимые слова не схлопываются — 長い заводится
    /// рядом с 社長 и 校長.
    #[test]
    fn companions_do_not_merge_independent_words_of_long() {
        real_dictionaries_or_skip!();

        let mut knowledge_set = KnowledgeSet::new();
        let created = knowledge_set.create_companion_vocab_cards("長", &NativeLanguage::Russian);
        let words: Vec<&str> = created
            .iter()
            .filter_map(|card| match card.card() {
                Card::Vocabulary(vocab) => Some(vocab.word().text()),
                _ => None,
            })
            .collect();

        assert_eq!(words, vec!["社長", "長い", "校長"]);
    }

    /// Редкая い-форма позже в списке не вытесняет существительное из
    /// топ-3: у 煙 [煙突, 煙, 禁煙, 煙い] картой остаётся 煙, а не 煙い.
    #[test]
    fn rare_iform_does_not_displace_the_noun_from_the_top_three() {
        real_dictionaries_or_skip!();

        let mut knowledge_set = KnowledgeSet::new();
        let created = knowledge_set.create_companion_vocab_cards("煙", &NativeLanguage::Russian);
        let words: Vec<&str> = created
            .iter()
            .filter_map(|card| match card.card() {
                Card::Vocabulary(vocab) => Some(vocab.word().text()),
                _ => None,
            })
            .collect();

        assert_eq!(words, vec!["煙突", "煙", "禁煙"]);
    }
}

mod cleanup_examples {
    use super::*;

    /// Словарная карта канона есть — пример под вариантом перебазируется
    /// на поверхность канона (вторая ветка правила: ребейс разрешён).
    #[test]
    fn cleanup_rebases_an_example_card_next_to_its_vocabulary_card() {
        // Arrange: the vocabulary card 祭 exists, so the example 祭り follows it.
        let mut set = KnowledgeSet::new();
        set.study_cards.insert(
            ulid::Ulid::new(),
            StudyCard::new(Card::Vocabulary(VocabularyCard::new(
                Question::new("祭".to_string()).unwrap(),
            ))),
        );
        set.study_cards.insert(
            ulid::Ulid::new(),
            StudyCard::new(Card::Example(ExampleCard::new("祭り", 7))),
        );

        // Act
        let report = set.cleanup_word_identity();

        // Assert
        assert_eq!(report.groups_merged, 0);
        assert_eq!(report.examples_rebased, 1);
        let example = set
            .study_cards()
            .values()
            .find(|sc| matches!(sc.card(), Card::Example(_)))
            .unwrap();
        assert!(
            matches!(example.card(), Card::Example(card) if card.word() == "祭" && card.sentence_id() == 7)
        );
    }

    /// При карте-варианте 祭り и без канона выживает пример под поверхностью
    /// самой карты, а не пример под каноном с меньшим Ulid: иначе свой пример
    /// теряется, а сирота под 祭 остаётся.
    #[test]
    fn cleanup_keeps_the_example_under_the_existing_card_surface() {
        // Arrange
        let mut set = KnowledgeSet::new();
        set.study_cards.insert(
            ulid::Ulid::from(1u128),
            StudyCard::new(create_vocab_card("祭り")),
        );
        set.study_cards.insert(
            ulid::Ulid::from(2u128),
            StudyCard::new(Card::Example(ExampleCard::new("祭", 7))),
        );
        let own_example = ulid::Ulid::from(3u128);
        set.study_cards.insert(
            own_example,
            StudyCard::new(Card::Example(ExampleCard::new("祭り", 7))),
        );

        // Act
        let report = set.cleanup_word_identity();

        // Assert
        assert_eq!(report.examples_rebased, 0);
        assert_eq!(report.removed, vec![ulid::Ulid::from(2u128)]);
        assert!(set.study_cards().contains_key(&own_example));
        let example = set.study_cards().get(&own_example).unwrap();
        assert!(matches!(example.card(), Card::Example(card) if card.word() == "祭り"));
    }

    #[test]
    fn cleanup_resolves_duplicate_example_cards_by_key_and_sentence_id() {
        // Arrange: the family vocabulary card makes the examples merge.
        let mut set = KnowledgeSet::new();
        set.study_cards.insert(
            ulid::Ulid::new(),
            StudyCard::new(Card::Vocabulary(VocabularyCard::new(
                Question::new("祭".to_string()).unwrap(),
            ))),
        );
        let first = ulid::Ulid::new();
        let second = ulid::Ulid::new();
        set.study_cards.insert(
            first,
            StudyCard::new(Card::Example(ExampleCard::new("祭り", 7))),
        );
        set.study_cards.insert(
            second,
            StudyCard::new(Card::Example(ExampleCard::new("祭", 7))),
        );

        // Act
        let report = set.cleanup_word_identity();

        // Assert: the example under the family card's surface wins.
        assert_eq!(report.removed.len(), 1);
        let survivor = if set.study_cards().contains_key(&first) {
            first
        } else {
            second
        };
        assert!(set.deleted_cards().contains(&report.removed[0]));
        assert_eq!(
            set.study_cards().len(),
            2,
            "vocabulary card plus one example"
        );
        let example = set.study_cards().get(&survivor).unwrap();
        assert!(
            matches!(example.card(), Card::Example(card) if card.word() == "祭" && card.sentence_id() == 7)
        );
    }

    /// Без словарной карты под каноном пример не ребазируется: иначе он
    /// прицепился бы к слову, которого в колоде нет.
    #[test]
    fn cleanup_keeps_a_lone_example_card_as_typed() {
        // Arrange
        let mut set = KnowledgeSet::new();
        set.study_cards.insert(
            ulid::Ulid::new(),
            StudyCard::new(Card::Example(ExampleCard::new("祭り", 7))),
        );

        // Act
        let report = set.cleanup_word_identity();

        // Assert
        assert_eq!(report.examples_rebased, 0);
        assert!(report.removed.is_empty());
        let example = set.study_cards().values().next().unwrap();
        assert!(
            matches!(example.card(), Card::Example(card) if card.word() == "祭り" && card.sentence_id() == 7)
        );
    }
}
