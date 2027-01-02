//! Counter-suffix presentation slide: sign, gloss and the full
//! readings table with irregulars highlighted.

use leptos::prelude::*;

/// Слайд показа счётного суффикса (issue #415): знак крупно, глосс, вся
/// таблица чтений (нерегулярные подсвечены). Слайд скроллится — паттерн
/// слайда грамматики (min-h, владелец выбрал полную таблицу на показе).
#[component]
pub(super) fn CounterSlide(
    suffix: String,
    meaning: String,
    table: Vec<(String, String, bool)>,
) -> impl IntoView {
    use super::super::counter_readings_table::{CounterReadingRow, CounterReadingsTable};
    let rows: Vec<CounterReadingRow> = table
        .into_iter()
        .map(|(number_label, reading, irregular)| CounterReadingRow {
            number: 0, // в таблице показа подсветки строк нет — число не нужно
            number_label,
            reading,
            irregular,
        })
        .collect();
    let stored_suffix = StoredValue::new(suffix);
    let stored_meaning = StoredValue::new(meaning);
    view! {
        <div class="space-y-4" data-testid="acquaintance-counter-slide">
            <p class=stored_suffix.with_value(|suf| {
                if suf.chars().count() > 1 {
                    "font-serif text-6xl text-center text-[var(--fg-black)] whitespace-nowrap"
                } else {
                    "font-serif text-6xl text-center text-[var(--fg-black)]"
                }
                    .to_string()
            })>
                {stored_suffix.get_value()}
            </p>
            <p class="font-body text-lg text-[var(--fg-muted)] text-center">
                {stored_meaning.get_value()}
            </p>
            <CounterReadingsTable
                rows=rows
                suffix=stored_suffix.get_value()
                test_id=Signal::derive(|| "acquaintance-counter-slide-table".to_string())
            />
        </div>
    }
}
