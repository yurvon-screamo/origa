mod add_kanji_modal;
mod add_kanji_modal_handlers;
mod add_kanji_modal_state;
mod content;
mod header;
mod kanji_card_item;
mod kanji_detail;
mod kanji_detail_parts;
#[cfg(all(target_arch = "wasm32", test))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod kanji_detail_wasm_tests;
mod kanji_item;
mod kanji_list;
#[cfg(all(target_arch = "wasm32", test))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod kanji_wasm_tests;

pub use content::KanjiContent;
pub use header::KanjiHeader;
pub use kanji_detail::KanjiDetail;

use crate::ui_components::{CardLayout, CardLayoutSize, PageLayout, PageLayoutVariant};
use leptos::prelude::*;

#[component]
pub fn Kanji() -> impl IntoView {
    let refresh_trigger = RwSignal::new(0u32);

    view! {
        <PageLayout variant=PageLayoutVariant::Full test_id="kanji-page">
            <CardLayout size=CardLayoutSize::Adaptive test_id="kanji-card">
                <KanjiHeader refresh_trigger=refresh_trigger />
                <KanjiContent refresh_trigger=refresh_trigger />
            </CardLayout>
        </PageLayout>
    }
}
