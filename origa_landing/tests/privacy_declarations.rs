//! Privacy-declaration gates (uwuwu#1902): what the app actually collects
//! (account + progress sync, Sentry diagnostics, Umami analytics from the
//! web app and the desktop/mobile builds, live speech recognition through
//! the platform recognizer) must be what `PrivacyInfo.xcprivacy` declares
//! and what the landing policy texts promise.
//!
//! Before the fix the iOS manifest declared an empty
//! `NSPrivacyCollectedDataTypes` array while the policy promised
//! "audio ... are never uploaded" — a store-review mismatch (App Store
//! privacy nutrition labels, Play Data Safety) and a false promise for the
//! live-ASR path, which runs through the platform recognizer (Android
//! `SpeechRecognizer` with `onDevice=false`, iOS
//! `SFSpeechAudioBufferRecognitionRequest` without
//! `requiresOnDeviceRecognition`). The audio-file transcription path is
//! genuinely on-device (Whisper WASM, model from the CDN) and stays
//! promised as such.

#![cfg(feature = "ssr")]

use std::fs;
use std::path::PathBuf;

use http::StatusCode;

use common::get;
use origa_landing::content::Locale;

mod common;

fn read_manifest(rel: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
    fs::read_to_string(path).expect("PrivacyInfo.xcprivacy is checked in")
}

/// The plist is machine-written, stable XML: plain string scanning is enough,
/// no plist/regex dependency is warranted in a test.
fn collected_types_section(plist: &str) -> String {
    let start = plist
        .find("<key>NSPrivacyCollectedDataTypes</key>")
        .expect("NSPrivacyCollectedDataTypes key present");
    let rest = &plist[start..];
    let end = rest
        .find("<key>NSPrivacyAccessedAPITypes</key>")
        .expect("NSPrivacyAccessedAPITypes key present");
    rest[..end].to_string()
}

/// The actual collection groups (uwuwu#1902): email/name/user id and
/// learning progress for the account, the anonymous install UUID sent to
/// Sentry, Umami page/screen views plus the IP-derived country, and the
/// Sentry diagnostics triple.
const EXPECTED_DATA_TYPES: &[&str] = &[
    "NSPrivacyCollectedDataTypeEmailAddress",
    "NSPrivacyCollectedDataTypeName",
    "NSPrivacyCollectedDataTypeUserID",
    "NSPrivacyCollectedDataTypeDeviceID",
    "NSPrivacyCollectedDataTypeOtherUsageData",
    "NSPrivacyCollectedDataTypeProductInteraction",
    "NSPrivacyCollectedDataTypeCoarseLocation",
    "NSPrivacyCollectedDataTypeCrashData",
    "NSPrivacyCollectedDataTypePerformanceData",
    "NSPrivacyCollectedDataTypeOtherDiagnosticData",
];

#[test]
fn privacy_manifest_declares_actual_collection() {
    let root = read_manifest("../tauri/gen/apple/PrivacyInfo.xcprivacy");
    let assets = read_manifest("../tauri/gen/apple/assets/PrivacyInfo.xcprivacy");
    assert_eq!(
        root, assets,
        "the two checked-in copies must stay identical"
    );

    let section = collected_types_section(&root);
    assert!(
        !section.contains("<array/>"),
        "NSPrivacyCollectedDataTypes is empty — the manifest hides the actual collection"
    );
    for expected in EXPECTED_DATA_TYPES {
        assert!(
            section.contains(&format!("<string>{expected}</string>")),
            "manifest must declare {expected}"
        );
    }
    // Per data dict: the Tracking flag must be <false/>; the linked flags
    // (4 true) mark email, name, user id and usage data as linked to the
    // account. The booleans are the only leaves besides the type names, so
    // counting pins the whole section.
    for dict in section.split("<dict>").skip(1) {
        let tracking_area = dict
            .split("NSPrivacyCollectedDataTypeTracking</key>")
            .nth(1)
            .expect("each collected-data dict declares a tracking flag");
        let flags = &tracking_area[..tracking_area.find("<key>").expect("purposes key follows")];
        assert!(
            !flags.contains("<true/>"),
            "no collected data type may be declared as tracking"
        );
    }
    assert_eq!(
        section.matches("<true/>").count(),
        4,
        "email, name, user id and usage data are linked to the account"
    );
}

#[test]
fn privacy_policy_discloses_app_analytics_and_platform_asr() {
    let en = Locale::En.content();
    let ru = Locale::Ru.content();

    for body in [en.privacy_body, ru.privacy_body] {
        for banned in ["never uploaded", "Whisper", "не передаются на сервер"] {
            assert!(
                !body.contains(banned),
                "false promise {banned:?} still present in the privacy policy"
            );
        }
    }
    // Umami covers the apps, not only the web.
    assert!(
        en.privacy_body.contains("desktop and mobile applications"),
        "the analytics row must cover desktop and mobile applications"
    );
    assert!(
        ru.privacy_body.contains("настольных и мобильных приложени"),
        "the analytics row must cover desktop and mobile applications"
    );
    // Live ASR goes through the platform recognizer.
    assert!(
        en.privacy_body
            .contains("speech recognition service built into"),
        "the policy must disclose the platform speech recognizer"
    );
    assert!(
        ru.privacy_body.contains("сервис распознавания речи"),
        "the policy must disclose the platform speech recognizer"
    );
    // OCR and audio-file transcription stay on-device — the honest half.
    assert!(
        en.privacy_body.contains("never leave your device")
            && ru.privacy_body.contains("не покидают ваше устройство"),
        "the on-device OCR and file-STT promise must stay"
    );

    // ko/vi/ja reuse the EN legal bodies — pin the reuse so a drift to a
    // stale translation cannot resurrect the false claims.
    for locale in [Locale::Ko, Locale::Vi, Locale::Ja] {
        let c = locale.content();
        assert_eq!(c.privacy_body, en.privacy_body);
        assert_eq!(c.terms_body, en.terms_body);
    }
}

#[test]
fn terms_disclose_platform_speech_recognition() {
    let en = Locale::En.content();
    let ru = Locale::Ru.content();
    assert!(
        !en.terms_body
            .contains("optional on-device optical character recognition and speech recognition"),
        "the terms must not promise on-device speech recognition"
    );
    assert!(
        !ru.terms_body
            .contains("локальные распознавание текста (OCR) и распознавание речи"),
        "the terms must not promise on-device speech recognition"
    );
    assert!(
        en.terms_body
            .contains("speech recognition service of your operating system"),
        "the terms must attribute live speech recognition to the platform service"
    );
    assert!(
        ru.terms_body
            .contains("сервисом распознавания вашей операционной системы"),
        "the terms must attribute live speech recognition to the platform service"
    );
}

#[test]
fn landing_strings_make_no_never_uploaded_promises() {
    // Per locale: (old local-title, cloud-silence, full-offline, local-STT)
    // markers that promised more than the app does.
    let cases: &[(Locale, &str, &str, &str, &str)] = &[
        (
            Locale::En,
            "Everything runs locally",
            "cloud",
            "Full functionality",
            "speech-to-text models run locally",
        ),
        (
            Locale::Ru,
            "Всё работает локально",
            "облак",
            "Полный функционал",
            "распознавания речи запускаются локально",
        ),
        (
            Locale::Ko,
            "모든 것이 로컬",
            "클라우드",
            "모든 기능",
            "음성 인식 모델이 기기에서 로컬",
        ),
        (
            Locale::Vi,
            "Mọi thứ chạy cục bộ",
            "đám mây",
            "Đầy đủ chức năng",
            "nhận dạng giọng nói chạy cục bộ",
        ),
        (
            Locale::Ja,
            "すべてローカル",
            "クラウド",
            "全機能",
            "音声認識のモデルは端末内",
        ),
    ];
    for (locale, old_title, cloud, full_offline, local_stt) in cases {
        let c = locale.content();
        assert!(
            !c.home_principle_local_title.contains(old_title),
            "{old_title:?} overpromises — the live ASR path is platform-side"
        );
        assert!(
            !c.home_principle_local_text.contains(cloud),
            "{cloud:?} overpromises — account sync, diagnostics and analytics use the network"
        );
        assert!(
            !c.home_principle_offline_text.contains(full_offline),
            "{full_offline:?} overpromises — live recognition and sync need a connection"
        );
        assert!(
            !c.faq_a3.contains(local_stt),
            "{local_stt:?} overpromises — the live ASR path is platform-side"
        );
        // The honest core stays: OCR really runs on the device.
        assert!(
            c.home_principle_local_text.contains("OCR"),
            "the local principle must keep the on-device OCR promise"
        );
    }
}

#[tokio::test]
async fn privacy_and_capture_pages_render_honest_texts_in_all_locales() {
    for locale in Locale::ALL {
        let prefix = locale.path_prefix();

        let (status, body) = get(&format!("{prefix}/privacy")).await;
        assert_eq!(
            status,
            StatusCode::OK,
            "privacy page must render for {prefix}"
        );
        assert!(
            body.contains(locale.content().privacy_h1),
            "{prefix}/privacy must render its h1"
        );
        assert!(
            body.contains("umami.origa.uwuwu.net"),
            "{prefix}/privacy must render the analytics disclosure"
        );
        assert!(
            !body.contains("never uploaded"),
            "false promise rendered on {prefix}/privacy"
        );

        let (status, body) = get(&format!("{prefix}/docs/capture")).await;
        assert_eq!(
            status,
            StatusCode::OK,
            "capture docs must render for {prefix}"
        );
        assert!(
            !body.contains("All processing happens locally"),
            "overbroad claim rendered on {prefix}/docs/capture"
        );
    }
    // The live-recognition exception must be spelled out where the docs
    // describe capture privacy (EN is the canonical wording).
    let (_, capture_en) = get("/docs/capture").await;
    assert!(
        capture_en.contains("operating system"),
        "the capture docs must disclose the platform speech recognizer"
    );
}
