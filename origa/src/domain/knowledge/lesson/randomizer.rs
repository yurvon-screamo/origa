use rand::{RngCore, SeedableRng};

/// The single source of randomness of one lesson build.
///
/// A lesson is assembled by several passes (selection, companions,
/// phrases, view generation); every draw of every pass comes from ONE
/// instance of this type, so a seed fixes the whole hand. The seed is an
/// ordinary input of the build: entropy in production, a constant under
/// test. Secrets and unguessable identifiers never come from here.
pub struct LessonRandomizer(rand::rngs::StdRng);

impl LessonRandomizer {
    /// A build whose hand is fixed by `seed`.
    pub fn from_seed(seed: u64) -> Self {
        Self(rand::rngs::StdRng::seed_from_u64(seed))
    }

    /// A build whose hand nobody chose: the seed is OS entropy.
    pub fn from_entropy() -> Self {
        Self::from_seed(rand::rng().next_u64())
    }
}

impl RngCore for LessonRandomizer {
    fn next_u32(&mut self) -> u32 {
        self.0.next_u32()
    }

    fn next_u64(&mut self) -> u64 {
        self.0.next_u64()
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        self.0.fill_bytes(dest);
    }
}

#[cfg(test)]
mod tests {
    use super::LessonRandomizer;
    use rand::{RngCore, SeedableRng};

    #[test]
    fn same_seed_yields_the_same_stream() {
        let mut first = LessonRandomizer::from_seed(7);
        let mut second = LessonRandomizer::from_seed(7);

        assert_eq!(first.next_u64(), second.next_u64());
        assert_eq!(first.next_u64(), second.next_u64());
    }

    #[test]
    fn different_seeds_yield_different_streams() {
        assert_ne!(
            LessonRandomizer::from_seed(7).next_u64(),
            LessonRandomizer::from_seed(8).next_u64()
        );
    }

    #[test]
    fn from_seed_matches_the_underlying_generator() {
        let mut wrapped = LessonRandomizer::from_seed(42);
        let mut plain = rand::rngs::StdRng::seed_from_u64(42);

        assert_eq!(wrapped.next_u32(), plain.next_u32());
    }

    #[test]
    fn from_entropy_yields_a_different_seed_every_time() {
        // 64 random bits colliding is not a realistic outcome; the test
        // guards against a constant or a zeroed source.
        assert_ne!(
            LessonRandomizer::from_entropy().next_u64(),
            LessonRandomizer::from_entropy().next_u64()
        );
    }
}
