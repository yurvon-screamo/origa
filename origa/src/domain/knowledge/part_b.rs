//! Part of `mod.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

impl ImportDedupIndex {
    pub(crate) fn from_cards<'a>(cards: impl Iterator<Item = &'a Card>) -> Self {
        let mut index = Self::default();
        for card in cards {
            index.insert(card);
        }
        index
    }

    pub(crate) fn insert(&mut self, card: &Card) {
        self.exact.insert(ImportDedupKey::new(card));
        if let Card::Vocabulary(vocab) = card {
            self.word_keys
                .insert(word_key(vocab.word().text()).as_str().to_string());
        }
    }

    pub(crate) fn remove(&mut self, card: &Card) {
        self.exact.remove(&ImportDedupKey::new(card));
        if let Card::Vocabulary(vocab) = card {
            self.word_keys
                .remove(word_key(vocab.word().text()).as_str());
        }
    }

    /// One checked family is one card: a member is rejected when any card
    /// of the same key is already indexed, whichever spelling it carries.
    pub(crate) fn rejects(&self, card: &Card) -> bool {
        if self.exact.contains(&ImportDedupKey::new(card)) {
            return true;
        }
        if let Card::Vocabulary(vocab) = card {
            let key = word_key(vocab.word().text());
            if self.word_keys.contains(key.as_str()) {
                return true;
            }
        }
        false
    }
}
pub(crate) fn deserialize_study_cards<'de, D>(
    deserializer: D,
) -> Result<HashMap<Ulid, StudyCard>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct StudyCardsVisitor;

    impl<'de> serde::de::Visitor<'de> for StudyCardsVisitor {
        type Value = HashMap<Ulid, StudyCard>;

        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            write!(f, "a map of study cards")
        }

        fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
        where
            A: serde::de::MapAccess<'de>,
        {
            let mut result = HashMap::new();
            while let Some(key) = map.next_key::<Ulid>()? {
                match map.next_value::<StudyCard>() {
                    Ok(value) => {
                        result.insert(key, value);
                    },
                    Err(e) => {
                        tracing::warn!("Skipping study card {}: {}", key, e);
                    },
                }
            }
            Ok(result)
        }
    }

    deserializer.deserialize_map(StudyCardsVisitor)
}
