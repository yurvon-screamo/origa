//! Правило уровня онбординга (uwuwu#3104, UC-3104-5).
//!
//! Механика JLPT под замену, uwuwu#3164: правило собрано в одном месте,
//! чтобы замена его нашла.

use std::str::FromStr;

use super::value_objects::JapaneseLevel;

/// Id набора известного списка для уровня: `N4` -> `jlpt_n4`.
pub fn jlpt_set_id(level: JapaneseLevel) -> String {
    format!("jlpt_n{}", level.as_number())
}

/// Уровень набора `jlpt_n4` -> `N4`; `None` для наборов других серий.
pub fn jlpt_set_level(id: &str) -> Option<JapaneseLevel> {
    let level = id.strip_prefix("jlpt_")?;
    JapaneseLevel::from_str(level).ok()
}

/// Уровни от N5 до `target` включительно.
pub fn cumulative_jlpt_levels(target: JapaneseLevel) -> Vec<JapaneseLevel> {
    JapaneseLevel::ALL
        .into_iter()
        .take_while(|level| *level <= target)
        .collect()
}

/// Целевой уровень импорта грамматики и кандзи: выбранный в онбординге,
/// иначе наибольший среди выбранных наборов, без наборов N5.
pub fn onboarding_target_level(
    selected: Option<JapaneseLevel>,
    set_levels: impl IntoIterator<Item = JapaneseLevel>,
) -> JapaneseLevel {
    selected
        .or_else(|| set_levels.into_iter().max())
        .unwrap_or(JapaneseLevel::N5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cumulative_never_passes_the_target() {
        for target in JapaneseLevel::ALL {
            assert!(
                cumulative_jlpt_levels(target)
                    .iter()
                    .all(|level| *level <= target)
            );
        }
    }
}
