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

    view! {
        <div class="p-6" data-testid=test_id_val>
            <div class="space-y-4">
                <div class="space-y-2">
                    <Text size={TextSize::Large}>
                        {t!(i18n, profile.about_app)}
                    </Text>
                    <div class="space-y-1 text-sm text-[var(--fg-muted)]">
                        <div class="flex gap-2">
                            <span>{t!(i18n, profile.version)}</span>
                            <span class="font-mono">{version::VERSION}</span>
                        </div>
                        <div class="font-mono text-xs min-w-0 truncate" data-testid="profile-build-info">
                            {t!(i18n, profile.commit)} {version::COMMIT}{" · "}{t!(i18n, profile.build_date)} {version::BUILD_DATE}
                        </div>
                    </div>
                </div>
            </div>
        </div>
    }
}
