use crate::i18n::*;
use crate::ui_components::TagVariant;
use origa::domain::Card as DomainCard;

#[cfg(test)]
use origa::domain::VocabularyCard;

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum CardType {
    #[default]
    Vocabulary,
    Kanji,
    Grammar,
    Phrase,
    Counter,
    Example,
}

impl CardType {
    pub fn label(&self, i18n: &I18nContext<Locale>) -> String {
        match self {
            CardType::Vocabulary => i18n
                .get_keys_untracked()
                .lesson()
                .word()
                .inner()
                .to_string(),
            CardType::Kanji => i18n
                .get_keys_untracked()
                .lesson()
                .kanji()
                .inner()
                .to_string(),
            CardType::Grammar => i18n
                .get_keys_untracked()
                .lesson()
                .grammar()
                .inner()
                .to_string(),
            CardType::Phrase => i18n
                .get_keys_untracked()
                .lesson()
                .phrase()
                .inner()
                .to_string(),
            CardType::Counter => i18n
                .get_keys_untracked()
                .lesson()
                .counter()
                .inner()
                .to_string(),
            CardType::Example => i18n
                .get_keys_untracked()
                .lesson()
                .example_tag()
                .inner()
                .to_string(),
        }
    }

    pub fn tag_variant(&self) -> TagVariant {
        // Card-type tags sit at one hierarchical level in the lesson
        // tags row: the non-interactive Default level for all types
        // (#2647 slice 5). The colored TagVariant API stays for
        // clickable chips and FSRS status semantics.
        match self {
            CardType::Vocabulary
            | CardType::Kanji
            | CardType::Grammar
            | CardType::Phrase
            | CardType::Counter
            | CardType::Example => TagVariant::Default,
        }
    }

    /// The domain card type of this display tag. Section order and other
    /// rules stay in the domain (`CardType::scoring_section`).
    pub fn domain(&self) -> origa::domain::CardType {
        match self {
            CardType::Vocabulary => origa::domain::CardType::Vocabulary,
            CardType::Kanji => origa::domain::CardType::Kanji,
            CardType::Grammar => origa::domain::CardType::Grammar,
            CardType::Phrase => origa::domain::CardType::Phrase,
            CardType::Counter => origa::domain::CardType::Counter,
            CardType::Example => origa::domain::CardType::Example,
        }
    }
}

impl From<&DomainCard> for CardType {
    fn from(card: &DomainCard) -> Self {
        match card {
            DomainCard::Vocabulary(_) => CardType::Vocabulary,
            DomainCard::Kanji(_) => CardType::Kanji,
            DomainCard::Grammar(_) => CardType::Grammar,
            DomainCard::Counter(_) => CardType::Counter,
            DomainCard::Phrase(_) => CardType::Phrase,
            DomainCard::Example(_) => CardType::Example,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_components::TagVariant;

    #[test]
    fn tag_variant_mapping() {
        assert_eq!(CardType::Vocabulary.tag_variant(), TagVariant::Default);
        assert_eq!(CardType::Kanji.tag_variant(), TagVariant::Default);
        assert_eq!(CardType::Grammar.tag_variant(), TagVariant::Default);
        assert_eq!(CardType::Phrase.tag_variant(), TagVariant::Default);
        assert_eq!(CardType::Counter.tag_variant(), TagVariant::Default);
        assert_eq!(CardType::Example.tag_variant(), TagVariant::Default);
    }

    #[test]
    fn from_domain_card_vocabulary() {
        // Only test the From impl when the dictionary is available
        let card = VocabularyCard::from_known_word("猫", &origa::domain::NativeLanguage::Russian);
        if let Ok(vocab) = card {
            let domain = DomainCard::Vocabulary(vocab);
            assert_eq!(CardType::from(&domain), CardType::Vocabulary);
        }
    }
}
