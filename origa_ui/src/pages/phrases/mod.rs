mod content;
pub(crate) mod header;
mod lazy_details;
pub(crate) mod phrase_card_item;
#[cfg(all(target_arch = "wasm32", test))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod phrases_wasm_tests;

pub use content::PhrasesContent;
pub use header::PhrasesHeader;

use crate::ui_components::{CardLayout, CardLayoutSize, PageLayout, PageLayoutVariant};
use leptos::prelude::*;

#[component]
pub fn Phrases() -> impl IntoView {
    let refresh_trigger = RwSignal::new(0u32);

    view! {
        <PageLayout variant=PageLayoutVariant::Full test_id="phrases-page">
            <CardLayout size=CardLayoutSize::Adaptive test_id="phrases-card">
                <PhrasesHeader />
                <PhrasesContent refresh_trigger=refresh_trigger />
            </CardLayout>
        </PageLayout>
    }
}
