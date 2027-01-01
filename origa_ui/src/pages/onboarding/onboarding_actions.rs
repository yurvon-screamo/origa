use crate::i18n::{Locale, locale_code};
use crate::loaders::loaded_jlpt_content;
use crate::repository::cdn_provider;
use crate::ui_components::{ToastData, ToastType};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_i18n::I18nContext;
use leptos_router::NavigateOptions;
use origa::domain::JapaneseLevel;
use origa::domain::recalculate_jlpt_progress_if_loaded;
use origa::traits::UserRepository;
use origa::use_cases::{
    CompleteOnboardingScoringUseCase, ImportOnboardingSetsUseCase, ImportProgressEvent,
    SaveOnboardingLoadUseCase, SkipOnboardingUseCase, USERNAME_MAX_CHARS,
};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::onboarding_state::OnboardingState;
use super::onboarding_state::OnboardingStep::Summary;
use super::telemetry::{track_onboarding_complete, track_step_complete};
#[allow(unused_imports, wildcard_imports)]
pub use self::part_a::*;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_b::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_c::*;
#[allow(unused_imports)]
mod part_c;

#[allow(unused_imports)]
mod part_b;

#[allow(unused_imports)]
mod part_a;


/// Sequence for save-error toast ids. Every push takes a fresh id: the
/// `ToastContainer` renders through `<For key=toast.id>`, so reusing an id
/// would leave the FIRST toast node (with its own auto-dismiss timer) in
/// charge — a quick retry would get the leftover window instead of a fresh
/// one. At most one error toast exists at a time regardless: the push
/// retains out every previous error toast first.
static SAVE_ERROR_TOAST_SEQ: AtomicUsize = AtomicUsize::new(0);



