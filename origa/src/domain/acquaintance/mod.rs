//! Режим знакомства с новыми картами.
//!
//! Рука — партия незнакомых карт, проводимая через показ и тренировку до
//! критерия, после чего вся рука целиком входит в SRS с первым ревью
//! на 04:00 следующего локального учебного дня. Рука эфемерна: состояние не персистится, прерывание — это
//! отсутствие записи.

#[cfg(test)]
mod completion_tests;
mod entry;
mod hand;
#[cfg(test)]
mod hand_tests;
mod phase;
mod seed;
#[cfg(test)]
mod training_tests;

pub use entry::AcquaintanceEntry;
pub use hand::{AcquaintanceHand, CRITERION_SUCCESSSES, HAND_MAX_SIZE};
pub use phase::{AcquaintanceSubphase, AnswerOutcome};
pub(crate) use seed::build_seeded_memory_state;
pub use seed::seed_first_review;
