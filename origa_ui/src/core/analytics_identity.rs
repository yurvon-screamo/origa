//! Identified analytics for a signed-in user (uwuwu#3140).
//!
//! After login the tracker gets `umami.identify(id, data)` with the opaque
//! account id (the TrailBase ULID, never the email) and exactly three
//! session data keys: `locale`, `jlpt`, `platform`. The same keys, plus
//! `device`, ride on the user events (`lesson_finish`, the onboarding
//! steps). Nothing personal goes into a beacon body.
//!
//! The tracker keeps the Distinct ID in memory and cannot reset it: a
//! logout reloads the document ([`reset_identity`] tells the caller whether
//! that is needed).

use crate::core::{analytics, platform};
use crate::i18n::{I18nContext, Locale, locale_code};
use crate::store::AuthStore;
use leptos::prelude::*;
use origa::domain::{JapaneseLevel, Step, User};

/// Session data of `identify`, sent at the moment of the call: exactly
/// `locale`, `jlpt` (the reference mapping of the current step, kept for
/// dashboard continuity), `step` (the Origa step, uwuwu#3164) and `platform`.
pub(crate) fn session_props(user: &User, locale: &str) -> Vec<(&'static str, String)> {
    vec![
        ("locale", locale.to_string()),
        ("jlpt", user.current_japanese_level().code().to_string()),
        ("step", user.current_step().to_string()),
        ("platform", platform::platform_name()),
    ]
}

/// `umami.identify(User::id(), session data)`. Repeat after every document
/// load and when the level of the same user changes.
pub(crate) fn identify_user(user: &User, locale: &str) {
    let props = session_props(user, locale);
    let props: Vec<(&str, &str)> = props.iter().map(|(k, v)| (*k, v.as_str())).collect();
    analytics::identify(&user.id().to_string(), &props);
}

/// `locale`, `device`, `platform`, the reference `jlpt` of the level and
/// the Origa `step` when either is known.
pub(crate) fn event_props(
    locale: &str,
    jlpt: Option<JapaneseLevel>,
    step: Option<Step>,
) -> Vec<(&'static str, String)> {
    let mut props = vec![
        ("locale", locale.to_string()),
        ("device", device().to_string()),
        ("platform", platform::platform_name()),
    ];
    if let Some(level) = jlpt {
        props.push(("jlpt", level.code().to_string()));
    }
    if let Some(step) = step {
        props.push(("step", step.to_string()));
    }
    props
}

/// Tracks `name` with [`event_props`].
pub(crate) fn track_user_event(
    name: &str,
    locale: &str,
    jlpt: Option<JapaneseLevel>,
    step: Option<Step>,
) {
    let props = event_props(locale, jlpt, step);
    let props: Vec<(&str, &str)> = props.iter().map(|(k, v)| (*k, v.as_str())).collect();
    analytics::track_event(name, &props);
}

/// One app-level effect (mounted in `App`): a user appearing, their level
/// changing or the interface language changing calls [`identify_user`]
/// with the tracked locale, so session data never goes stale against the
/// events. A repeated signal write carrying the same (id, step, locale)
/// triple (the session refresh right after login) does not re-send. The
/// user leaving after a sent identify reloads the document, because the
/// tracker cannot forget a Distinct ID; the session is already cleared
/// at that point, so the reload lands on `/login` through the route guard.
pub(crate) fn install_identity_effect(auth_store: AuthStore, i18n: I18nContext<Locale>) {
    let last_sent = StoredValue::new(None::<(String, String, String)>);
    Effect::new(move |_| {
        let locale = locale_code(&i18n.get_locale());
        let identified = auth_store.user.with(|user| {
            user.as_ref()
                .map(|user| (user.id(), user.current_step().to_string()))
        });
        match identified {
            Some((_, level)) => {
                let Some(user) = auth_store.user.get_untracked() else {
                    return;
                };
                let sent = (user.id().to_string(), level, locale.to_string());
                if last_sent.get_value() != Some(sent.clone()) {
                    identify_user(&user, locale);
                    last_sent.set_value(Some(sent));
                }
            },
            None => {
                last_sent.set_value(None);
                if analytics::reset_identity() {
                    if let Err(error) = crate::core::tauri::reload_current_webview() {
                        tracing::warn!("analytics: reload after logout failed: {error}");
                    }
                }
            },
        }
    });
}

/// Pure device classifier for event properties. Mobile when the UA
/// identifies a phone/tablet browser, or when a Macintosh UA carries real
/// touch — the canonical iPadOS 13+ desktop-mode signature (`navigator.
/// platform` reports "MacIntel" there, but `maxTouchPoints` is >1 on iPads
/// and 0–1 on desktop Macs). Note: Umami's own device dimension is UA-only
/// and keeps classifying those iPads as desktop — this property
/// deliberately diverges (see ADR-054 §5).
pub(crate) fn classify_device(user_agent: &str, max_touch_points: u32) -> &'static str {
    let ua = user_agent.to_lowercase();
    let phone_class = ["android", "iphone", "ipad", "ipod", "mobile"]
        .iter()
        .any(|token| ua.contains(token));
    let ipad_desktop_mode = ua.contains("macintosh") && max_touch_points > 1;
    if phone_class || ipad_desktop_mode {
        "mobile"
    } else {
        "desktop"
    }
}

/// Live device read for event properties. Non-DOM falls back to "desktop":
/// telemetry is best-effort and must never panic (ADR-054 contract).
pub(crate) fn device() -> &'static str {
    let Some(window) = web_sys::window() else {
        return "desktop";
    };
    let navigator = window.navigator();
    let user_agent = navigator.user_agent().unwrap_or_default();
    // web-sys exposes the IDL `long` — never negative in practice, so a
    // failed conversion (defensive) degrades to "no touch".
    let max_touch_points = u32::try_from(navigator.max_touch_points()).unwrap_or(0);
    classify_device(&user_agent, max_touch_points)
}

#[cfg(all(target_arch = "wasm32", test))]
mod wasm_tests {
    use super::*;
    use origa::domain::NativeLanguage;

    #[wasm_bindgen_test::wasm_bindgen_test]
    fn session_props_carry_locale_jlpt_step_platform() {
        let user = User::new(
            "person@origa.local".to_string(),
            NativeLanguage::English,
            None,
        );
        let props = session_props(&user, "ru");
        let keys: Vec<&str> = props.iter().map(|(key, _)| *key).collect();
        assert_eq!(keys, ["locale", "jlpt", "step", "platform"]);
        assert_eq!(props[0].1, "ru");
        assert_eq!(props[1].1, user.current_japanese_level().code());
        assert_eq!(props[2].1, user.current_step().to_string());
        // `platform_name()` reads the live `navigator`, which the async
        // `device_ai` tests of the same `core::` group override across their
        // `.await` points. No `.await` separates the two reads, so the prop
        // is pinned to what the function returns at this very tick instead
        // of to a fixed identifier (uwuwu#3216).
        assert_eq!(props[3].1, platform::platform_name());
    }
}
