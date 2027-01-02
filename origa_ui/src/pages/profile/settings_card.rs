use crate::core::version;
use crate::i18n::*;
use crate::ui_components::{Text, TextSize};
use leptos::prelude::*;

#[component]
pub fn SettingsCard(#[prop(optional, into)] test_id: Signal<String>) -> impl IntoView {
    let i18n = use_i18n();
    let test_id_val = move || {
        let val = test_id.get();
        if val.is_empty() { None } else { Some(val) }
    };
    // Each value on its own row (uwuwu#3569): the full commit hash and
    // the build date no longer share one truncated line, and the legal
    // block that follows carries its own padding, so the card has none
    // at the bottom.
    let version_label: Signal<String> =
        Signal::derive(move || t_string!(i18n, profile.version).to_string());
    let commit_label: Signal<String> =
        Signal::derive(move || t_string!(i18n, profile.commit).to_string());
    let date_label: Signal<String> =
        Signal::derive(move || t_string!(i18n, profile.build_date).to_string());

    view! {
        <div class="px-6 pt-6" data-testid=test_id_val>
            <div class="space-y-4">
                <div class="space-y-2">
                    <Text size={TextSize::Large}>
                        {t!(i18n, profile.about_app)}
                    </Text>
                    <div class="space-y-1 text-sm text-[var(--fg-muted)]" data-testid="profile-about-rows">
                        <AboutRow label=version_label value=version::VERSION row_id="profile-about-version" />
                        <AboutRow label=commit_label value=version::COMMIT row_id="profile-about-commit" />
                        <AboutRow label=date_label value=version::BUILD_DATE row_id="profile-about-build-date" />
                    </div>
                </div>
            </div>
        </div>
    }
}

/// One «label: value» row of the About block. The value breaks anywhere
/// (`break-all`): a 40-character commit hash must not overflow the card on
/// a phone width, and nothing is cut with an ellipsis.
#[component]
fn AboutRow(
    #[prop(into)] label: Signal<String>,
    value: &'static str,
    row_id: &'static str,
) -> impl IntoView {
    view! {
        <div class="flex gap-2 min-w-0 items-baseline" data-testid=row_id>
            <span class="shrink-0">{label}</span>
            <span class="font-mono text-xs min-w-0 break-all" data-testid="profile-about-value">
                {value}
            </span>
        </div>
    }
}
