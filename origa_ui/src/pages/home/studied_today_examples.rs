//! «Изучали сегодня» на главной: значения карточек примеров (uwuwu#3488).
//!
//! `compute_studied_today` читает перевод предложения только из кэша
//! деталей примеров; chunk с предложением главная сама не грузит. Этот
//! модуль публикует список в сигнале, дозагружает недостающие куски тем
//! же загрузчиком, что страница «Примеры», и после загрузки дополняет
//! значения из кэша.

use futures::future::join_all;
use leptos::prelude::*;
use leptos::task::spawn_local;
use origa::domain::NativeLanguage;
use origa::traits::CdnProvider;

use super::dashboard_stats::RecentlyStudiedItem;
use crate::loaders::example_loader::load_example_detail_via;
use crate::repository::cdn_provider;

pub(crate) fn missing_example_sentence_ids(items: &[RecentlyStudiedItem]) -> Vec<u32> {
    let mut ids: Vec<u32> = items
        .iter()
        .filter_map(|item| item.example_sentence_id)
        .filter(|id| origa::dictionary::example::get_cached_example_detail(*id).is_none())
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// Дополняет значения карточек примеров из кэша; карточки остальных
/// типов не трогает. Повторное применение ничего не меняет.
pub(crate) fn apply_cached_example_meanings(
    items: &mut [RecentlyStudiedItem],
    lang: &NativeLanguage,
) {
    for item in items.iter_mut() {
        let Some(sentence_id) = item.example_sentence_id else {
            continue;
        };
        // Заголовок карточки примера — предложение (uwuwu#3573): он
        // заполняется из того же кэша, что и значение.
        if let Some(detail) = origa::dictionary::example::get_cached_example_detail(sentence_id) {
            let meaning = detail.translation(lang).map(str::to_string);
            item.japanese = detail.text;
            if let Some(meaning) = meaning {
                item.meaning = meaning;
            }
        }
    }
}

/// Грузит куски с перечисленными предложениями. Возвращает число
/// неудач: карточка без деталей остаётся без строки значения, повторной
/// загрузки в том же заходе нет.
pub(crate) async fn backfill_via<P: CdnProvider>(provider: &P, sentence_ids: &[u32]) -> usize {
    let results = join_all(
        sentence_ids
            .iter()
            .map(|id| load_example_detail_via(provider, *id)),
    )
    .await;
    let failed = results.iter().filter(|r| r.is_err()).count();
    if failed > 0 {
        tracing::warn!(
            failed,
            total = sentence_ids.len(),
            "Home example details chunks failed to load"
        );
    }
    failed
}

/// Единственная точка записи `recent_studied` на главной: публикует
/// список и запускает дозагрузку. После загрузки значения берутся из
/// текущего списка в сигнале (синк мог переписать его за время загрузки).
pub(crate) fn publish_studied_today(
    recent_studied: RwSignal<Vec<RecentlyStudiedItem>>,
    items: Vec<RecentlyStudiedItem>,
    lang: NativeLanguage,
    disposed: StoredValue<()>,
) {
    let missing = missing_example_sentence_ids(&items);
    recent_studied.set(items);
    if missing.is_empty() {
        return;
    }
    spawn_local(async move {
        backfill_via(cdn_provider(), &missing).await;
        if disposed.is_disposed() {
            return;
        }
        recent_studied.update(|current| apply_cached_example_meanings(current, &lang));
    });
}

#[cfg(test)]
#[path = "studied_today_examples_tests.rs"]
mod tests;
