//! Card-view generators, one module per card family.
//!
//! quiz: word-card formats (quiz, yes/no, phrase quiz, counter
//! binding); kanji_meaning / kanji_reading / kanji_writing: the kanji
//! triad; grammar_quiz: grammar-rule quizzes. reading_parts aligns a
//! word with its reading for the kanji-reading generator. The public
//! generate_* paths are re-exported here so callers keep one address.

mod grammar_quiz;
mod kanji_meaning;
mod kanji_reading;
mod kanji_writing;
pub(super) mod kun_reading;
mod quiz;
mod reading_options;
pub(super) mod reading_parts;

pub(crate) use grammar_quiz::generate_grammar_quiz;
pub(crate) use kanji_meaning::generate_kanji_meaning;
pub(crate) use kanji_reading::generate_kanji_reading_word;
pub(crate) use kanji_writing::generate_kanji_writing;
pub(crate) use quiz::{
    generate_counter_binding_items, generate_phrase_quiz, generate_quiz, generate_yesno,
};
