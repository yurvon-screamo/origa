use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use ulid::Ulid;

use crate::dictionary::kanji_components::StrokeTile;
use crate::domain::Card;
use crate::domain::knowledge::card::CardType;
use crate::domain::srs::RateMode;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuizOption {
    text: String,
    is_correct: bool,
    #[serde(default)]
    tag: Option<String>,
}

impl QuizOption {
    pub fn new(text: String, is_correct: bool, tag: Option<String>) -> Self {
        Self {
            text,
            is_correct,
            tag,
        }
    }

    pub fn new_simple(text: String, is_correct: bool) -> Self {
        Self {
            text,
            is_correct,
            tag: None,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_correct(&self) -> bool {
        self.is_correct
    }

    pub fn tag(&self) -> Option<&str> {
        self.tag.as_deref()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum QuizMode {
    #[default]
    Single,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuizCard {
    card: Card,
    options: Vec<QuizOption>,
    #[serde(default)]
    mode: QuizMode,
}

impl QuizCard {
    pub fn new(card: Card, options: Vec<QuizOption>, mode: QuizMode) -> Self {
        Self {
            card,
            options,
            mode,
        }
    }

    pub fn card(&self) -> &Card {
        &self.card
    }

    pub fn options(&self) -> &[QuizOption] {
        &self.options
    }

    pub fn mode(&self) -> QuizMode {
        self.mode
    }

    pub fn check_answer(&self, index: usize) -> bool {
        self.options
            .get(index)
            .map(|o| o.is_correct())
            .unwrap_or(false)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct YesNoCard {
    card: Card,
    word: String,
    statement: String,
    is_correct: bool,
}

impl YesNoCard {
    pub fn new(card: Card, word: String, statement: String, is_correct: bool) -> Self {
        Self {
            card,
            word,
            statement,
            is_correct,
        }
    }

    pub fn card(&self) -> &Card {
        &self.card
    }

    pub fn word(&self) -> &str {
        &self.word
    }

    pub fn statement(&self) -> &str {
        &self.statement
    }

    pub fn is_correct(&self) -> bool {
        self.is_correct
    }

    pub fn check_answer(&self, user_said_yes: bool) -> bool {
        (self.is_correct && user_said_yes) || (!self.is_correct && !user_said_yes)
    }
}

impl<'de> Deserialize<'de> for YesNoCard {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        // Manual impl (rather than derive) to backfill the legacy
        // single-field `statement_text` shape; see `split_legacy_statement_text`.
        #[derive(Deserialize)]
        struct Wire {
            card: Card,
            is_correct: bool,
            #[serde(default)]
            word: Option<String>,
            #[serde(default)]
            statement: Option<String>,
            #[serde(default)]
            statement_text: Option<String>,
        }

        let wire = Wire::deserialize(deserializer)?;

        let (word, statement) = match (wire.word, wire.statement) {
            (Some(word), Some(statement)) => (word, statement),
            (Some(word), None) => (word, String::new()),
            (None, Some(statement)) => (String::new(), statement),
            (None, None) => wire
                .statement_text
                .as_deref()
                .map(split_legacy_statement_text)
                .unwrap_or_default(),
        };

        Ok(YesNoCard {
            card: wire.card,
            word,
            statement,
            is_correct: wire.is_correct,
        })
    }
}

/// Recovers `word` and `statement` from a legacy `statement_text` joined
/// by `" \n "` (the format emitted by `generate_yesno`). When the
/// separator is absent the whole string becomes `statement`.
fn split_legacy_statement_text(joined: &str) -> (String, String) {
    const SEP: &str = " \n ";
    match joined.split_once(SEP) {
        Some((word, statement)) => (word.trim().to_string(), statement.trim().to_string()),
        None => (String::new(), joined.to_string()),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrammarInfo {
    rule_id: Option<Ulid>,
    /// Bare Japanese pattern. View-only runtime structure — it is never
    /// persisted, but `alias` keeps old serialized records with the
    /// pre-rename `title` key parseable should that ever change.
    #[serde(alias = "title")]
    pattern: String,
    description: String,
}

impl GrammarInfo {
    pub fn new(rule_id: Option<Ulid>, pattern: String, description: String) -> Self {
        Self {
            rule_id,
            pattern,
            description,
        }
    }

    pub fn rule_id(&self) -> Option<Ulid> {
        self.rule_id
    }

    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    pub fn description(&self) -> &str {
        &self.description
    }
}

/// One wrong option of a kanji meaning quiz, with the components that
/// tell it from the target (uwuwu #3447, US-2): shown on the answer side
/// after a mistake so the learner sees what differs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastOption {
    /// The option text (the neighbour's meaning).
    text: String,
    /// The neighbour kanji itself.
    kanji: char,
    /// Direct components of the target that the neighbour does not have.
    target_differing: Vec<String>,
    /// Direct components of the neighbour that the target does not have.
    own_differing: Vec<String>,
}

impl ContrastOption {
    pub fn new(
        text: String,
        kanji: char,
        target_differing: Vec<String>,
        own_differing: Vec<String>,
    ) -> Self {
        Self {
            text,
            kanji,
            target_differing,
            own_differing,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn kanji(&self) -> char {
        self.kanji
    }

    pub fn target_differing(&self) -> &[String] {
        &self.target_differing
    }

    pub fn own_differing(&self) -> &[String] {
        &self.own_differing
    }
}

/// One zone of the kanji constructor (uwuwu #3481, US-1): the place and
/// size of a tile inside the kanji, with the strokes the learner must
/// cover it with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConstructorZone {
    id: usize,
    tile: StrokeTile,
}

impl ConstructorZone {
    pub fn new(id: usize, tile: StrokeTile) -> Self {
        Self { id, tile }
    }

    pub fn id(&self) -> usize {
        self.id
    }

    /// Frame `[x, y, w, h]` of the zone on the canvas, in canvas units.
    pub fn frame(&self) -> [f32; 4] {
        self.tile.frame
    }

    /// Element of the zone's tile; `None` for an unnamed one.
    pub fn element(&self) -> Option<char> {
        self.tile.element
    }

    /// Strokes that solve the zone.
    pub fn strokes(&self) -> &[String] {
        &self.tile.strokes
    }
}

/// Kanji constructor step (uwuwu #3481, US-1): given the meaning and the
/// readings, assemble the kanji from stroke tiles into the zones of its
/// shape. `tiles` is the bank: the kanji's own tiles plus look-alike
/// distractors; a placement names tiles by bank index.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KanjiWritingCard {
    card: Card,
    meaning: String,
    readings: String,
    zones: Vec<ConstructorZone>,
    tiles: Vec<StrokeTile>,
    /// Strokes of the kanji that no tile holds; drawn with the answer.
    #[serde(default)]
    rest: Vec<String>,
}

impl KanjiWritingCard {
    pub fn new(
        card: Card,
        meaning: String,
        readings: String,
        zones: Vec<ConstructorZone>,
        tiles: Vec<StrokeTile>,
        rest: Vec<String>,
    ) -> Self {
        Self {
            card,
            meaning,
            readings,
            zones,
            tiles,
            rest,
        }
    }

    pub fn card(&self) -> &Card {
        &self.card
    }

    pub fn meaning(&self) -> &str {
        &self.meaning
    }

    pub fn readings(&self) -> &str {
        &self.readings
    }

    pub fn zones(&self) -> &[ConstructorZone] {
        &self.zones
    }

    /// The bank: tile `i` is placed by the index `i`.
    pub fn tiles(&self) -> &[StrokeTile] {
        &self.tiles
    }

    /// Strokes of the kanji that no zone asks for (a stroke of the kanji
    /// itself, not of a component): with the right tile in every zone
    /// they complete the glyph.
    pub fn rest_strokes(&self) -> &[String] {
        &self.rest
    }

    /// Labels of the learner's placement, zone by zone: the element of the
    /// placed tile, `?` for an empty zone or an unnamed tile.
    pub fn placement_labels(&self, placed: &[Option<usize>]) -> Vec<String> {
        self.zones
            .iter()
            .enumerate()
            .map(|(index, _)| {
                placed
                    .get(index)
                    .copied()
                    .flatten()
                    .and_then(|tile| self.tiles.get(tile))
                    .map_or_else(|| "?".to_string(), StrokeTile::label)
            })
            .collect()
    }

    /// Per-zone correctness of a placement, zone by zone in zone order.
    /// A zone is right when the placed tile repeats its strokes; an
    /// empty zone counts as wrong.
    pub fn zone_correct(&self, placed: &[Option<usize>]) -> Vec<bool> {
        self.zones
            .iter()
            .enumerate()
            .map(|(index, zone)| {
                placed
                    .get(index)
                    .copied()
                    .flatten()
                    .and_then(|tile| self.tiles.get(tile))
                    .is_some_and(|tile| tile.strokes == zone.tile.strokes)
            })
            .collect()
    }

    pub fn is_correct(&self, placed: &[Option<usize>]) -> bool {
        placed.len() == self.zones.len() && self.zone_correct(placed).iter().all(|v| *v)
    }
}

/// Kanji word-reading step (uwuwu #3447, US-3): one word read without
/// furigana over the studied kanji. `target` is the char index of the
/// studied kanji in `word`. Options are whole-word readings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KanjiWordReadingCard {
    card: Card,
    word: String,
    translation: String,
    options: Vec<QuizOption>,
    target: usize,
    audio: Option<String>,
}

impl KanjiWordReadingCard {
    pub fn new(
        card: Card,
        word: String,
        translation: String,
        options: Vec<QuizOption>,
        target: usize,
        audio: Option<String>,
    ) -> Self {
        Self {
            card,
            word,
            translation,
            options,
            target,
            audio,
        }
    }

    pub fn card(&self) -> &Card {
        &self.card
    }

    pub fn word(&self) -> &str {
        &self.word
    }

    pub fn translation(&self) -> &str {
        &self.translation
    }

    pub fn options(&self) -> &[QuizOption] {
        &self.options
    }

    pub fn target(&self) -> usize {
        self.target
    }

    pub fn audio(&self) -> Option<&str> {
        self.audio.as_deref()
    }
}

/// Kanji meaning quiz (uwuwu #3447, US-2): the meaning quiz whose wrong
/// options are orthographic neighbours, each carrying its differing
/// components for the answer side.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KanjiMeaningCard {
    card: Card,
    quiz: QuizCard,
    contrast: Vec<ContrastOption>,
}

impl KanjiMeaningCard {
    pub fn new(card: Card, quiz: QuizCard, contrast: Vec<ContrastOption>) -> Self {
        Self {
            card,
            quiz,
            contrast,
        }
    }

    pub fn card(&self) -> &Card {
        &self.card
    }

    pub fn quiz(&self) -> &QuizCard {
        &self.quiz
    }

    pub fn contrast(&self) -> &[ContrastOption] {
        &self.contrast
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrammarQuizCard {
    card: Card,
    grammar_info: GrammarInfo,
    word_text: String,
    quiz: QuizCard,
}

impl GrammarQuizCard {
    pub fn new(card: Card, grammar_info: GrammarInfo, word_text: String, quiz: QuizCard) -> Self {
        Self {
            card,
            grammar_info,
            word_text,
            quiz,
        }
    }

    pub fn card(&self) -> &Card {
        &self.card
    }

    pub fn grammar_info(&self) -> &GrammarInfo {
        &self.grammar_info
    }

    pub fn word_text(&self) -> &str {
        &self.word_text
    }

    pub fn quiz(&self) -> &QuizCard {
        &self.quiz
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LessonCardView {
    Normal(Card),
    Quiz(QuizCard),
    YesNo(YesNoCard),
    Reversed(Card),
    GrammarMutated {
        card: Card,
        grammar_info: GrammarInfo,
    },
    PhraseListen {
        card: Card,
        audio_file: String,
        options: Vec<QuizOption>,
    },
    /// Audio-recall: the word is never shown on the question side — the
    /// learner hears it (CDN pitch audio / TTS, resolved by the UI) and
    /// self-assesses with know / don't know. The answer side is the classic
    /// word + translation. Audio availability is a render-time concern: the
    /// UI degrades this view to `Normal` when no audio source exists.
    AudioRecall(Card),
    /// Textbook example recall (#528): the question side shows a sentence
    /// using the word (no translation), the learner self-assesses
    /// understood / didn't understand, the answer side reveals the phrase
    /// translation with the word highlighted. The self-assessment is a
    /// training signal only — it never feeds FSRS (see issue #528).
    /// Sentence data (text/translations) is resolved by the UI through the
    /// examples loader; the view degrades to `Normal` when the word has no
    /// examples on the CDN.
    Example {
        card: Card,
        sentence_id: u32,
        start: i32,
        end: i32,
        /// #528 v3: `true` for a premiere companion (the first showing,
        /// attached to its word — not a review, not counted in the
        /// lesson progress); `false` for a due SRS review of an example
        /// card. serde default keeps the wire back-compatible.
        #[serde(default)]
        premiere: bool,
        /// #528 v3 owner request: AUDIO mode (the word-card AudioRecall
        /// etalon) — the question side plays the sentence and hides its
        /// text until the reveal. Only due reviews sample it (50%,
        /// like the word PROB_LATE_AUDIO_VIEW); premieres always show
        /// the text (a first encounter needs reading).
        #[serde(default)]
        audio: bool,
    },
    GrammarQuiz(GrammarQuizCard),
    KanjiMeaning(KanjiMeaningCard),
    KanjiWordReading(KanjiWordReadingCard),
    KanjiWriting(KanjiWritingCard),
    /// Пачка связок счётного суффикса (issue #415): каждая цифра ×
    /// суффикс — отдельный показ классическим «знаю / не знаю»,
    /// порядок — `CounterCard::binding_showcase`. Чтение резолвится из
    /// реестра на рендере (wire несёт только число).
    CounterBindings {
        card: Card,
        items: Vec<CounterBindingItem>,
    },
}

/// Один показ пачки: число × суффикс.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CounterBindingItem {
    number: u8,
}

impl CounterBindingItem {
    pub fn new(number: u8) -> Self {
        Self { number }
    }

    pub fn number(&self) -> u8 {
        self.number
    }
}

impl LessonCardView {
    pub fn card(&self) -> &Card {
        match self {
            LessonCardView::Normal(card)
            | LessonCardView::Reversed(card)
            | LessonCardView::GrammarMutated { card, .. }
            | LessonCardView::PhraseListen { card, .. }
            | LessonCardView::AudioRecall(card)
            | LessonCardView::Example { card, .. } => card,
            LessonCardView::Quiz(quiz) => quiz.card(),
            LessonCardView::YesNo(yc) => yc.card(),
            LessonCardView::GrammarQuiz(gq) => gq.card(),
            LessonCardView::KanjiMeaning(km) => km.card(),
            LessonCardView::KanjiWordReading(kr) => kr.card(),
            LessonCardView::KanjiWriting(kw) => kw.card(),
            LessonCardView::CounterBindings { card, .. } => card,
        }
    }

    /// Вердикт одиночного выбора в вариантах-викторинах (uwuwu#3102, пункт 2
    /// аудита). `None` — вид не отвечает на выбор варианта одиночным
    /// вердиктом; мультивыбор разбирает `QuizCard::check_multi_answers`.
    pub fn single_choice_correct(&self, option_index: usize) -> Option<bool> {
        match self {
            LessonCardView::Quiz(q) => Some(q.check_answer(option_index)),
            LessonCardView::GrammarQuiz(gq) => Some(gq.quiz().check_answer(option_index)),
            LessonCardView::KanjiMeaning(km) => Some(km.quiz().check_answer(option_index)),
            LessonCardView::KanjiWordReading(kr) => {
                kr.options().get(option_index).map(|o| o.is_correct())
            },
            LessonCardView::PhraseListen { options, .. } => {
                options.get(option_index).map(|o| o.is_correct())
            },
            _ => None,
        }
    }

    pub fn grammar_info(&self) -> Option<&GrammarInfo> {
        match self {
            LessonCardView::GrammarMutated { grammar_info, .. } => Some(grammar_info),
            LessonCardView::GrammarQuiz(gq) => Some(gq.grammar_info()),
            LessonCardView::Normal(_)
            | LessonCardView::Quiz(_)
            | LessonCardView::YesNo(_)
            | LessonCardView::Reversed(_)
            | LessonCardView::PhraseListen { .. }
            | LessonCardView::AudioRecall(_)
            | LessonCardView::Example { .. }
            | LessonCardView::CounterBindings { .. }
            | LessonCardView::KanjiMeaning(_)
            | LessonCardView::KanjiWordReading(_)
            | LessonCardView::KanjiWriting(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LessonCard {
    #[serde(default = "Ulid::nil")]
    card_id: Ulid,
    view: LessonCardView,
    #[serde(default)]
    is_short_term: bool,
}

impl LessonCard {
    pub fn new(card_id: Ulid, view: LessonCardView, is_short_term: bool) -> Self {
        Self {
            card_id,
            view,
            is_short_term,
        }
    }

    pub fn card_id(&self) -> Ulid {
        self.card_id
    }

    pub fn view(&self) -> &LessonCardView {
        &self.view
    }

    pub fn into_view(self) -> LessonCardView {
        self.view
    }

    pub fn is_short_term(&self) -> bool {
        self.is_short_term
    }

    pub fn card(&self) -> &Card {
        self.view.card()
    }

    pub fn grammar_info(&self) -> Option<&GrammarInfo> {
        self.view.grammar_info()
    }

    /// Режим оценки слота (uwuwu#3102, пункт 1 аудита): фраза в любом
    /// слоте — `PhraseReview`; краткосрочная карта — `ShortTerm`; грамматика
    /// и кандзи — свои режимы; остальное (в том числе счётный суффикс) —
    /// классический «знаю / не знаю».
    pub fn rate_mode(&self) -> RateMode {
        if CardType::from(self.card()) == CardType::Phrase {
            return RateMode::PhraseReview;
        }
        if self.is_short_term {
            return RateMode::ShortTerm;
        }
        match CardType::from(self.card()) {
            CardType::Grammar => RateMode::GrammarReview,
            CardType::Kanji => RateMode::KanjiReview,
            _ => RateMode::StandardLesson,
        }
    }

    fn card_type(&self) -> CardType {
        CardType::from(self.view.card())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LessonData {
    pub cards: Vec<(Ulid, LessonCard)>,
    pub core_count: usize,
}

impl LessonData {
    pub fn card_ids(&self) -> Vec<Ulid> {
        self.cards.iter().map(|(id, _)| *id).collect()
    }

    pub fn cards_map(&self) -> HashMap<Ulid, LessonCard> {
        self.cards
            .iter()
            .map(|(id, card)| (*id, card.clone()))
            .collect()
    }

    pub fn total_count(&self) -> usize {
        self.cards.len()
    }

    pub fn phrase_count(&self) -> usize {
        self.cards
            .iter()
            .filter(|(_, lc)| lc.card_type() == CardType::Phrase)
            .count()
    }

    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    pub fn contains_key(&self, id: &Ulid) -> bool {
        self.cards.iter().any(|(card_id, _)| card_id == id)
    }

    pub fn len(&self) -> usize {
        self.cards.len()
    }

    pub fn get(&self, id: &Ulid) -> Option<&LessonCard> {
        self.cards
            .iter()
            .find(|(card_id, _)| card_id == id)
            .map(|(_, card)| card)
    }

    pub fn keys(&self) -> impl Iterator<Item = &Ulid> {
        self.cards.iter().map(|(id, _)| id)
    }

    pub fn values(&self) -> impl Iterator<Item = &LessonCard> {
        self.cards.iter().map(|(_, card)| card)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Ulid, &LessonCard)> {
        self.cards.iter().map(|(id, card)| (id, card))
    }

    pub fn into_cards(self) -> Vec<(Ulid, LessonCard)> {
        self.cards
    }
}

impl<'de> Deserialize<'de> for LessonData {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        // Wire mirror of `LessonData` used for the `card_id` backfill
        // (legacy lessons serialised before multi-show expansion stored
        // the card id only in the slot key). When a field is added to
        // `LessonData`, it MUST be mirrored here, otherwise it will be
        // silently dropped on deserialisation. The
        // `lesson_data_roundtrip_preserves_all_fields` test guards this
        // contract automatically — keep it in sync with new fields.
        #[derive(Deserialize)]
        struct Wire {
            #[serde(default)]
            cards: Vec<(Ulid, LessonCard)>,
            #[serde(default)]
            core_count: usize,
        }

        let mut wire = Wire::deserialize(deserializer)?;
        for (slot_id, lc) in &mut wire.cards {
            if lc.card_id.is_nil() {
                lc.card_id = *slot_id;
            }
        }
        Ok(LessonData {
            cards: wire.cards,
            core_count: wire.core_count,
        })
    }
}

impl IntoIterator for LessonData {
    type Item = (Ulid, LessonCard);
    type IntoIter = std::vec::IntoIter<(Ulid, LessonCard)>;

    fn into_iter(self) -> Self::IntoIter {
        self.cards.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Card;
    use crate::domain::knowledge::{
        CounterCard, GrammarRuleCard, KanjiCard, PhraseCard, VocabularyCard,
    };
    use crate::domain::value_objects::Question;

    fn make_vocabulary_lesson_card(id: Ulid) -> (Ulid, LessonCard) {
        let card = Card::Vocabulary(VocabularyCard::new(
            Question::new("test".to_string()).unwrap(),
        ));
        (id, LessonCard::new(id, LessonCardView::Normal(card), false))
    }

    fn make_phrase_lesson_card(id: Ulid) -> (Ulid, LessonCard) {
        let card = Card::Phrase(PhraseCard::new_test_with_id(id));
        (id, LessonCard::new(id, LessonCardView::Normal(card), false))
    }

    fn normal_card(card: Card, is_short_term: bool) -> LessonCard {
        LessonCard::new(Ulid::new(), LessonCardView::Normal(card), is_short_term)
    }

    fn counter_card() -> Card {
        crate::dictionary::counters::init_minimal_counters();
        Card::Counter(CounterCard::new("本"))
    }

    #[test]
    fn rate_mode_phrase_in_any_slot() {
        let card = make_phrase_lesson_card(Ulid::new()).1;
        assert_eq!(card.rate_mode(), RateMode::PhraseReview);
    }

    #[test]
    fn rate_mode_vocab_by_short_term_flag() {
        let question = Question::new("test".to_string()).unwrap();
        let vocab = || Card::Vocabulary(VocabularyCard::new(question.clone()));
        assert_eq!(normal_card(vocab(), true).rate_mode(), RateMode::ShortTerm);
        assert_eq!(
            normal_card(vocab(), false).rate_mode(),
            RateMode::StandardLesson
        );
    }

    #[test]
    fn rate_mode_grammar_kanji_counter() {
        let grammar = normal_card(Card::Grammar(GrammarRuleCard::new_test()), false);
        assert_eq!(grammar.rate_mode(), RateMode::GrammarReview);
        let kanji = normal_card(Card::Kanji(KanjiCard::new_test("本".to_string())), false);
        assert_eq!(kanji.rate_mode(), RateMode::KanjiReview);
        assert_eq!(
            normal_card(counter_card(), false).rate_mode(),
            RateMode::StandardLesson
        );
    }

    #[test]
    fn rate_mode_short_term_wins_over_card_type() {
        let kanji = normal_card(Card::Kanji(KanjiCard::new_test("本".to_string())), true);
        assert_eq!(kanji.rate_mode(), RateMode::ShortTerm);
    }

    #[test]
    fn rate_mode_phrase_wins_over_short_term() {
        let (id, card) = make_phrase_lesson_card(Ulid::new());
        let short_term = LessonCard::new(id, card.into_view(), true);
        assert_eq!(short_term.rate_mode(), RateMode::PhraseReview);
    }

    fn quiz_view(card: Card, correct_index: usize) -> LessonCardView {
        let options: Vec<QuizOption> = (0..4)
            .map(|i| QuizOption::new_simple(format!("opt{i}"), i == correct_index))
            .collect();
        LessonCardView::Quiz(QuizCard::new(card, options, QuizMode::Single))
    }

    #[test]
    fn single_choice_verdict_by_option_index() {
        let view = quiz_view(Card::Phrase(PhraseCard::new(Ulid::new())), 2);
        assert_eq!(view.single_choice_correct(2), Some(true));
        assert_eq!(view.single_choice_correct(1), Some(false));
    }

    #[test]
    fn single_choice_grammar_quiz_and_phrase_listen() {
        let quiz = QuizCard::new(
            Card::Phrase(PhraseCard::new(Ulid::new())),
            vec![QuizOption::new_simple("a".to_string(), false)],
            QuizMode::Single,
        );
        let grammar = LessonCardView::GrammarQuiz(GrammarQuizCard::new(
            Card::Phrase(PhraseCard::new(Ulid::new())),
            GrammarInfo::new(None, "p".to_string(), "d".to_string()),
            "w".to_string(),
            quiz,
        ));
        assert_eq!(grammar.single_choice_correct(0), Some(false));
        let listen = LessonCardView::PhraseListen {
            card: Card::Phrase(PhraseCard::new(Ulid::new())),
            audio_file: String::new(),
            options: vec![QuizOption::new_simple("a".to_string(), true)],
        };
        assert_eq!(listen.single_choice_correct(0), Some(true));
        assert_eq!(listen.single_choice_correct(7), None);
    }

    #[test]
    fn single_choice_none_for_non_quiz_views() {
        let view = LessonCardView::Normal(Card::Phrase(PhraseCard::new(Ulid::new())));
        assert_eq!(view.single_choice_correct(0), None);
    }

    #[test]
    fn lesson_data_constructor_preserves_all_cards() {
        let vocab_1 = Ulid::new();
        let vocab_2 = Ulid::new();
        let phrase_1 = Ulid::new();
        let phrase_2 = Ulid::new();

        let cards = vec![
            make_phrase_lesson_card(phrase_1),
            make_vocabulary_lesson_card(vocab_1),
            make_phrase_lesson_card(phrase_2),
            make_vocabulary_lesson_card(vocab_2),
        ];
        let core_count = cards.len();
        let data = LessonData { cards, core_count };

        assert_eq!(data.total_count(), 4);
        assert_eq!(data.core_count, 4);
        assert_eq!(data.phrase_count(), 2);

        assert!(data.contains_key(&vocab_1));
        assert!(data.contains_key(&vocab_2));
        assert!(data.contains_key(&phrase_1));
        assert!(data.contains_key(&phrase_2));
    }

    #[test]
    fn lesson_data_constructor_handles_empty() {
        let data = LessonData {
            cards: vec![],
            core_count: 0,
        };

        assert!(data.is_empty());
        assert_eq!(data.core_count, 0);
        assert_eq!(data.total_count(), 0);
    }

    #[test]
    fn lesson_data_core_count_independent_of_phrase_position() {
        // After interleaving, phrases live inside the core section; core_count
        // must reflect the interleaved layout (phrases counted as core) while
        // phrase_count still identifies them by type.
        let vocab_1 = Ulid::new();
        let phrase_1 = Ulid::new();
        let vocab_2 = Ulid::new();

        let cards = vec![
            make_vocabulary_lesson_card(vocab_1),
            make_phrase_lesson_card(phrase_1),
            make_vocabulary_lesson_card(vocab_2),
        ];
        let data = LessonData {
            cards,
            core_count: 3,
        };

        assert_eq!(data.core_count, 3);
        assert_eq!(data.phrase_count(), 1);
        assert_eq!(
            data.phrase_count(),
            data.cards
                .iter()
                .filter(|(_, lc)| lc.card_type() == CardType::Phrase)
                .count()
        );
    }

    /// Roundtrip guard for the manual `Deserialize` impl: every field of
    /// `LessonData` must survive a serialise → deserialise cycle. The
    /// impl uses a local `Wire` mirror struct (see `impl Deserialize for
    /// LessonData`); forgetting to mirror a new field there would let
    /// the field vanish silently on load. This test fails the moment
    /// such a regression is introduced.
    #[test]
    fn lesson_data_roundtrip_preserves_all_fields() {
        let card_id = Ulid::new();
        let slot_id = Ulid::new();
        let view = LessonCardView::Normal(Card::Vocabulary(VocabularyCard::new(
            Question::new("猫".to_string()).expect("valid question"),
        )));
        let original = LessonData {
            cards: vec![(slot_id, LessonCard::new(card_id, view.clone(), true))],
            core_count: 1,
        };

        let json = serde_json::to_string(&original).expect("serialize LessonData");
        let restored: LessonData = serde_json::from_str(&json).expect("deserialize LessonData");

        assert_eq!(restored.core_count, original.core_count);
        assert_eq!(restored.cards.len(), original.cards.len());
        let (restored_slot, restored_lc) = &restored.cards[0];
        assert_eq!(
            *restored_slot, slot_id,
            "slot id (tuple key) must roundtrip"
        );
        assert_eq!(
            restored_lc.card_id(),
            card_id,
            "explicit card_id must roundtrip (not be overwritten by the slot-id backfill)"
        );
        assert!(
            restored_lc.is_short_term(),
            "is_short_term flag must roundtrip"
        );
        assert_eq!(
            restored_lc.view(),
            &view,
            "LessonCardView payload must roundtrip"
        );
    }

    /// Guards the legacy backfill branch of the manual `Deserialize`
    /// impl: when a `LessonCard` was serialised without an explicit
    /// `card_id` (nil ULID), the deserialiser must repopulate it from
    /// the slot id (the tuple key). This is the only non-trivial
    /// transformation in the impl and the roundtrip test above does
    /// not exercise it (it uses an explicit non-nil card_id).
    #[test]
    fn lesson_data_deserialize_backfills_nil_card_id_from_slot() {
        let slot_id = Ulid::new();
        let view = LessonCardView::Normal(Card::Vocabulary(VocabularyCard::new(
            Question::new("猫".to_string()).expect("valid question"),
        )));
        let view_json = serde_json::to_string(&view).expect("serialize view");
        // Simulates a legacy payload: the inner card object omits
        // `card_id`, so `#[serde(default = "Ulid::nil")]` yields the
        // nil ULID and triggers the backfill branch.
        let legacy_json = format!(
            r#"{{"cards":[["{slot_id}",{{"view":{view_json},"is_short_term":false}}]],"core_count":1}}"#,
        );

        let restored: LessonData =
            serde_json::from_str(&legacy_json).expect("deserialize legacy LessonData");

        let (restored_slot, restored_lc) = &restored.cards[0];
        assert_eq!(*restored_slot, slot_id, "slot id must roundtrip");
        assert_eq!(
            restored_lc.card_id(),
            slot_id,
            "nil card_id must be backfilled from the slot id"
        );
    }

    /// Wire-format contract for `LessonCardView::AudioRecall`: the variant
    /// must survive a serde roundtrip so persisted lesson payloads stay
    /// loadable. LessonData itself is never synced across clients, but the
    /// roundtrip still pins the enum's externally-tagged wire shape.
    #[test]
    fn example_view_roundtrips_through_serde() {
        let view = LessonCardView::Example {
            card: Card::Vocabulary(VocabularyCard::new(
                Question::new("家族".to_string()).expect("valid question"),
            )),
            sentence_id: 42,
            start: 3,
            end: 5,
            premiere: true,
            audio: false,
        };

        let json = serde_json::to_string(&view).expect("serialize Example view");
        let restored: LessonCardView =
            serde_json::from_str(&json).expect("deserialize Example view");

        assert_eq!(restored, view);
        assert!(
            json.contains("Example"),
            "wire shape must keep the variant tag: {json}"
        );
    }

    /// Wire-format contract for `LessonCardView::AudioRecall` (see the
    /// Example test above for why the roundtrip is pinned).
    #[test]
    fn audio_recall_view_roundtrips_through_serde() {
        let view = LessonCardView::AudioRecall(Card::Vocabulary(VocabularyCard::new(
            Question::new("温度".to_string()).expect("valid question"),
        )));

        let json = serde_json::to_string(&view).expect("serialize AudioRecall view");
        let restored: LessonCardView =
            serde_json::from_str(&json).expect("deserialize AudioRecall view");

        assert_eq!(restored, view);
        assert!(
            json.contains("AudioRecall"),
            "wire shape must keep the variant tag: {json}"
        );
    }

    /// Wire contract пачки связок: вариант и числа переживают serde
    /// roundtrip (issue #415).
    #[test]
    fn counter_bindings_view_roundtrips_through_serde() {
        use crate::dictionary::counters::tests::init_test_counters;
        init_test_counters();
        let mut counter = CounterCard::new(crate::dictionary::counters::tests::TEST_HON);
        counter.ensure_registry_bindings();

        let view = LessonCardView::CounterBindings {
            card: Card::Counter(counter),
            items: vec![CounterBindingItem::new(3), CounterBindingItem::new(10)],
        };
        let json = serde_json::to_string(&view).expect("serialize CounterBindings view");
        let restored: LessonCardView =
            serde_json::from_str(&json).expect("deserialize CounterBindings view");

        assert_eq!(restored, view);
        assert!(json.contains("CounterBindings"), "wire tag: {json}");
        assert_eq!(view.card().content_key(), "本");
    }

    /// AudioRecall exposes the wrapped card and no grammar info — same
    /// accessor contract as the other single-card variants.
    #[test]
    fn audio_recall_accessors_return_card_and_no_grammar_info() {
        let card = Card::Vocabulary(VocabularyCard::new(
            Question::new("温度".to_string()).expect("valid question"),
        ));
        let view = LessonCardView::AudioRecall(card.clone());

        assert_eq!(view.card(), &card);
        assert_eq!(view.grammar_info(), None);
    }

    mod yesno_card_deserialize_tests {
        use super::*;

        fn sample_card() -> Card {
            Card::Vocabulary(VocabularyCard::new(
                Question::new("温度".to_string()).expect("valid question"),
            ))
        }

        fn sample_card_json() -> String {
            serde_json::to_string(&sample_card()).expect("serialize card")
        }

        #[test]
        fn yesno_card_roundtrip_preserves_fields() {
            let original = YesNoCard::new(
                sample_card(),
                "温度".to_string(),
                "спортивное состязание, матч, игра".to_string(),
                true,
            );

            let json = serde_json::to_string(&original).expect("serialize YesNoCard");
            let restored: YesNoCard = serde_json::from_str(&json).expect("deserialize YesNoCard");

            assert_eq!(restored.card(), original.card());
            assert_eq!(restored.word(), "温度");
            assert_eq!(restored.statement(), "спортивное состязание, матч, игра");
            assert!(restored.is_correct());
        }

        #[test]
        fn yesno_card_serialized_new_shape_omits_statement_text() {
            let card = YesNoCard::new(
                sample_card(),
                "温度".to_string(),
                "перевод".to_string(),
                false,
            );

            let json = serde_json::to_string(&card).expect("serialize YesNoCard");
            assert!(
                !json.contains("statement_text"),
                "new shape must not emit legacy `statement_text`: {json}"
            );
            assert!(json.contains("\"word\""));
            assert!(json.contains("\"statement\""));
        }

        #[test]
        fn yesno_card_deserialize_backfills_from_legacy_statement_text() {
            let json = format!(
                r#"{{"card":{},"statement_text":"温度 \n спортивное состязание","is_correct":true}}"#,
                sample_card_json()
            );

            let restored: YesNoCard =
                serde_json::from_str(&json).expect("deserialize legacy shape");

            assert_eq!(restored.word(), "温度");
            assert_eq!(restored.statement(), "спортивное состязание");
            assert!(restored.is_correct());
        }

        #[test]
        fn yesno_card_deserialize_legacy_without_separator() {
            let json = format!(
                r#"{{"card":{},"statement_text":"no separator here","is_correct":false}}"#,
                sample_card_json()
            );

            let restored: YesNoCard =
                serde_json::from_str(&json).expect("deserialize legacy shape");

            assert_eq!(restored.word(), "");
            assert_eq!(restored.statement(), "no separator here");
            assert!(!restored.is_correct());
        }

        #[test]
        fn yesno_card_deserialize_partial_new_shape_word_only() {
            let json = format!(
                r#"{{"card":{},"word":"温度","is_correct":true}}"#,
                sample_card_json()
            );

            let restored: YesNoCard =
                serde_json::from_str(&json).expect("deserialize partial new shape");

            assert_eq!(restored.word(), "温度");
            assert_eq!(restored.statement(), "");
            assert!(restored.is_correct());
        }

        #[test]
        fn yesno_card_deserialize_partial_new_shape_statement_only() {
            let json = format!(
                r#"{{"card":{},"statement":"only statement","is_correct":true}}"#,
                sample_card_json()
            );

            let restored: YesNoCard =
                serde_json::from_str(&json).expect("deserialize partial new shape");

            assert_eq!(restored.word(), "");
            assert_eq!(restored.statement(), "only statement");
            assert!(restored.is_correct());
        }

        #[test]
        fn yesno_card_deserialize_missing_card_errors() {
            let json = r#"{"word":"温度","statement":"x","is_correct":true}"#;

            let result: Result<YesNoCard, _> = serde_json::from_str(json);
            assert!(
                result.is_err(),
                "missing `card` must be a hard error, not a silent default"
            );
        }

        #[test]
        fn yesno_card_deserialize_missing_is_correct_errors() {
            let json = format!(
                r#"{{"card":{},"word":"温度","statement":"x"}}"#,
                sample_card_json()
            );

            let result: Result<YesNoCard, _> = serde_json::from_str(&json);
            assert!(
                result.is_err(),
                "missing `is_correct` must be a hard error: the answer-key must not silently default"
            );
        }

        #[test]
        fn yesno_card_deserialize_prefers_new_fields_over_legacy_statement_text() {
            let json = format!(
                r#"{{"card":{},"word":"新","statement":"new-stmt","statement_text":"legacy \n old","is_correct":true}}"#,
                sample_card_json()
            );

            let restored: YesNoCard = serde_json::from_str(&json).expect("deserialize mixed shape");

            assert_eq!(restored.word(), "新");
            assert_eq!(restored.statement(), "new-stmt");
        }

        /// Legacy statement_text without the `" \n "` separator (na-adjective
        /// edge): the whole string lands in `statement`, `word` stays empty.
        /// Pins the data-shape contract for the degraded legacy case.
        #[test]
        fn yesno_card_deserialize_legacy_na_adjective_edge() {
            let json = format!(
                r#"{{"card":{},"statement_text":"静か","is_correct":true}}"#,
                sample_card_json()
            );

            let restored: YesNoCard =
                serde_json::from_str(&json).expect("deserialize legacy shape");

            assert_eq!(restored.word(), "");
            assert_eq!(restored.statement(), "静か");
        }

        /// Minimal shape with only `card` + `is_correct` (no word/statement/
        /// statement_text): both text fields default to empty rather than
        /// erroring, since they are recoverable display-only data.
        #[test]
        fn yesno_card_deserialize_only_card_and_is_correct_yields_empty_strings() {
            let json = format!(r#"{{"card":{},"is_correct":true}}"#, sample_card_json());

            let restored: YesNoCard =
                serde_json::from_str(&json).expect("deserialize minimal shape");

            assert_eq!(restored.word(), "");
            assert_eq!(restored.statement(), "");
            assert!(restored.is_correct());
        }
    }
}
