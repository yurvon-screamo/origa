//! Privacy-declaration gates (uwuwu#1902): what the app actually collects
//! (account + progress sync, Sentry diagnostics and the anonymous feedback
//! form, Umami analytics from the web app and the desktop/mobile builds,
//! audio handed to the platform speech recognizers) must be what
//! `PrivacyInfo.xcprivacy` declares and what the landing policy texts
//! promise.
//!
//! Audio routing per the ADR-035 matrix (fork rev f4acf72): the OCR model
//! always runs on-device. File audio transcription runs on-device
//! (Whisper WASM) on the web, Windows, Linux, iOS and Android; on macOS the
//! native `device_ai_recognize_file` path is registered
//! (`tauri/src/lib.rs` gates it to `target_os = "macos"`) and uses
//! `SFSpeechURLRecognitionRequest` without `requiresOnDeviceRecognition` —
//! the audio may go to Apple's speech service. Live microphone recognition
//! (macOS, iOS, Android) runs through the platform recognizer as well. The
//! texts below must keep that distinction: no "never uploaded" promise for
//! the macOS path, no "everything runs locally / everything works offline"
//! promises for the product as a whole.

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

/// Expected collected-data declarations: (type, linked, purposes). The
/// diagnostics triple is linked because the persistent install UUID is set
/// as the Sentry user scope — device-level linking by Apple's definition.
const EXPECTED_DATA_TYPES: &[(&str, bool, &[&str])] = &[
    (
        "NSPrivacyCollectedDataTypeEmailAddress",
        true,
        &["NSPrivacyCollectedDataTypePurposeAppFunctionality"],
    ),
    (
        "NSPrivacyCollectedDataTypeName",
        true,
        &["NSPrivacyCollectedDataTypePurposeAppFunctionality"],
    ),
    (
        "NSPrivacyCollectedDataTypeUserID",
        true,
        &["NSPrivacyCollectedDataTypePurposeAppFunctionality"],
    ),
    (
        "NSPrivacyCollectedDataTypeOtherUsageData",
        true,
        &["NSPrivacyCollectedDataTypePurposeAppFunctionality"],
    ),
    (
        "NSPrivacyCollectedDataTypeOtherUserContent",
        false,
        &["NSPrivacyCollectedDataTypePurposeAppFunctionality"],
    ),
    (
        "NSPrivacyCollectedDataTypeDeviceID",
        false,
        &["NSPrivacyCollectedDataTypePurposeAnalytics"],
    ),
    (
        "NSPrivacyCollectedDataTypeProductInteraction",
        false,
        &["NSPrivacyCollectedDataTypePurposeAnalytics"],
    ),
    (
        "NSPrivacyCollectedDataTypeCoarseLocation",
        false,
        &["NSPrivacyCollectedDataTypePurposeAnalytics"],
    ),
    (
        "NSPrivacyCollectedDataTypeCrashData",
        true,
        &["NSPrivacyCollectedDataTypePurposeAnalytics"],
    ),
    (
        "NSPrivacyCollectedDataTypePerformanceData",
        true,
        &["NSPrivacyCollectedDataTypePurposeAnalytics"],
    ),
    (
        "NSPrivacyCollectedDataTypeOtherDiagnosticData",
        true,
        &["NSPrivacyCollectedDataTypePurposeAnalytics"],
    ),
];

fn flag_after(dict: &str, key: &str) -> bool {
    let rest = dict
        .split(&format!("<key>{key}</key>"))
        .nth(1)
        .expect("key present in data dict");
    let until_next_key = &rest[..rest.find("<key>").expect("a following key exists")];
    until_next_key.contains("<true/>")
}

fn purposes_of(dict: &str) -> Vec<&str> {
    let rest = dict
        .split("<key>NSPrivacyCollectedDataTypePurposes</key>")
        .nth(1)
        .expect("purposes key present");
    let array = &rest[..rest.find("</array>").expect("purposes array closes")];
    array
        .split("<string>")
        .skip(1)
        .map(|piece| &piece[..piece.find("</string>").expect("string closes")])
        .collect()
}

fn type_of(dict: &str) -> &str {
    let rest = dict
        .split("<key>NSPrivacyCollectedDataType</key>")
        .nth(1)
        .expect("type key present");
    let value = &rest[..rest.find("</string>").expect("type string closes")];
    value.trim().trim_start_matches("<string>")
}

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

    let dicts: Vec<&str> = section.split("<dict>").skip(1).collect();
    assert_eq!(
        dicts.len(),
        EXPECTED_DATA_TYPES.len(),
        "the manifest must declare exactly the expected collected-data dicts"
    );
    for (dict, (expected_type, expected_linked, expected_purposes)) in
        dicts.iter().zip(EXPECTED_DATA_TYPES)
    {
        assert_eq!(
            type_of(dict),
            *expected_type,
            "unexpected collected-data type or ordering drift"
        );
        assert!(
            !flag_after(dict, "NSPrivacyCollectedDataTypeTracking"),
            "{expected_type} must not be declared as tracking"
        );
        assert_eq!(
            flag_after(dict, "NSPrivacyCollectedDataTypeLinked"),
            *expected_linked,
            "{expected_type}: linked flag must match the actual collection"
        );
        assert_eq!(
            purposes_of(dict),
            expected_purposes.to_vec(),
            "{expected_type}: purposes must match the actual use"
        );
    }
}

#[test]
fn privacy_policy_discloses_platform_asr_per_adr035_matrix() {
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
    // The macOS exception (ADR-035: native file-ASR on macOS goes to the
    // Apple speech service) and the mobile live-ASR path must be disclosed.
    assert!(
        en.privacy_body.contains("built into macOS")
            && ru.privacy_body.contains("встроенный в macOS"),
        "the policy must scope on-device transcription away from macOS"
    );
    assert!(
        en.privacy_body
            .contains("speech recognition service of your operating system")
            && ru
                .privacy_body
                .contains("распознавания речи вашей операционной системы"),
        "the policy must disclose the platform speech recognizer"
    );
    // OCR stays on-device everywhere — the honest half of the promise.
    assert!(
        en.privacy_body.contains("never leave your device")
            && ru.privacy_body.contains("не покидают ваше устройство"),
        "the on-device OCR promise must stay"
    );
    // The anonymous feedback form goes to Sentry — disclosed.
    assert!(
        en.privacy_body.contains("feedback form") && ru.privacy_body.contains("обратной связи"),
        "the policy must disclose the in-app feedback form"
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
            .contains("performed on your device or by the speech recognition service"),
        "the terms must keep the platform-dependent attribution"
    );
    assert!(
        ru.terms_body
            .contains("на вашем устройстве или сервисом распознавания вашей операционной системы"),
        "the terms must keep the platform-dependent attribution"
    );
}

#[test]
fn landing_strings_make_no_never_uploaded_promises() {
    // Per locale: (old local-title, cloud-silence, full-offline download,
    // full-offline meta, local-STT) markers that promised more than the app
    // does.
    let cases: &[(Locale, &str, &str, &str, &str, &str)] = &[
        (
            Locale::En,
            "Everything runs locally",
            "cloud",
            "Everything works offline",
            "All platforms work offline",
            "speech-to-text models run locally",
        ),
        (
            Locale::Ru,
            "Всё работает локально",
            "облак",
            "всё работает офлайн",
            "Все платформы — офлайн",
            "распознавания речи запускаются локально",
        ),
        (
            Locale::Ko,
            "모든 것이 로컬",
            "클라우드",
            "모든 것이 오프라인에서 작동",
            "모든 플랫폼 오프라인",
            "음성 인식 모델이 기기에서 로컬",
        ),
        (
            Locale::Vi,
            "Mọi thứ chạy cục bộ",
            "đám mây",
            "",
            "",
            "nhận dạng giọng nói chạy cục bộ",
        ),
        (
            Locale::Ja,
            "すべてローカル",
            "クラウド",
            "すべてオフラインで動作",
            "全プラットフォームでオフライン動作",
            "音声認識のモデルは端末内",
        ),
    ];
    for (locale, old_title, cloud, full_offline, full_offline_meta, local_stt) in cases {
        let c = locale.content();
        assert!(
            !c.home_principle_local_title.contains(old_title),
            "{old_title:?} overpromises — the live ASR path is platform-side"
        );
        assert!(
            !c.home_principle_local_text.contains(cloud),
            "{cloud:?} overpromises — account sync, diagnostics and analytics use the network"
        );
        for (field_value, marker, what) in [
            (
                c.home_principle_offline_text,
                full_offline,
                "home offline principle",
            ),
            (c.download_subtitle, full_offline, "download subtitle"),
            (
                c.download_meta_description,
                full_offline_meta,
                "download meta description",
            ),
        ] {
            if marker.is_empty() {
                continue;
            }
            assert!(
                !field_value.contains(marker),
                "{marker:?} overpromises in the {what} — live recognition and sync need a connection"
            );
        }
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

/// Banned markers for the docs pages fixed together with capture.md
/// (getting-started, vocabulary, index, limitations) — per locale, matched
/// against the markdown sources on disk.
const DOCS_BANNED_MARKERS: &[(Locale, &str, &[&str])] = &[
    (
        Locale::En,
        "transcribes it on-device",
        &[
            "transcribes it on-device",
            "with on-device speech recognition",
            "on-device OCR and speech recognition",
            "how on-device recognition works",
            "the app runs offline",
        ],
    ),
    (
        Locale::Ru,
        "расшифровывает его на устройстве",
        &[
            "расшифровывает его на устройстве",
            "распознавания речи на устройстве",
            "распознавание речи на устройстве",
            "распознавание на устройстве",
            "приложение работает офлайн",
        ],
    ),
    (
        Locale::Ja,
        "端末上に文字起こし",
        &[
            "端末上に文字起こし",
            "端末上の音声認識で文字起こし",
            "端末上のOCRと音声認識",
            "端末上で動くOCR",
            "端末上での認識の仕組み",
            "アプリはオフラインで動作します",
        ],
    ),
    (
        Locale::Ko,
        "기기에서 음성 인식 모델로 전사",
        &[
            "기기에서 음성 인식 모델로 전사",
            "기기 내 음성 인식으로 전사",
            "기기 내 OCR과 음성 인식",
            "기기 내 인식의 작동 방식",
            "앱이 오프라인으로 작동합니다",
        ],
    ),
    (
        Locale::Vi,
        "chép lại trên máy",
        &[
            "chép lại trên máy",
            "nhận dạng giọng nói trên máy",
            "giọng nói trên máy:",
            "nhận dạng trên máy hoạt động",
            "ứng dụng chạy ngoại tuyến",
        ],
    ),
];

#[test]
fn docs_pages_keep_the_platform_asr_scoping() {
    for (locale, _, markers) in DOCS_BANNED_MARKERS {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("content/docs")
            .join(locale.as_str());
        for page in [
            "getting-started",
            "vocabulary",
            "index",
            "limitations",
            "capture",
        ] {
            let path = dir.join(format!("{page}.md"));
            let text = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("docs page {} must exist: {e}", path.display()));
            for marker in markers.iter() {
                assert!(
                    !text.contains(marker),
                    "{} still overpromises: {marker:?}",
                    path.display()
                );
            }
            // The macOS exception must stay disclosed on the capture page.
            if page == "capture" {
                let marker = match locale {
                    Locale::En => "built into macOS",
                    Locale::Ru => "macOS (Apple)",
                    Locale::Ja => "macOS内蔵",
                    Locale::Ko => "macOS 내장",
                    Locale::Vi => "của macOS",
                };
                assert!(
                    text.contains(marker),
                    "capture.md ({}) must keep the macOS platform-speech disclosure",
                    locale.as_str()
                );
            }
        }
    }
}

#[tokio::test]
async fn privacy_and_capture_pages_render_honest_texts_in_all_locales() {
    // Per-locale capture-page markers that promised more than the app does
    // (EN plus the translated old claims); empty entries are skipped.
    let capture_markers: &[(Locale, &[&str])] = &[
        (
            Locale::En,
            &["All processing happens locally", "never uploaded"],
        ),
        (
            Locale::Ru,
            &["Обработка полностью локальная", "никогда не загружаются"],
        ),
        (
            Locale::Ja,
            &[
                "すべての処理はローカル",
                "アップロードされることはありません",
            ],
        ),
        (Locale::Ko, &["모든 처리는 로컬", "업로드되지 않습니다"]),
        (
            Locale::Vi,
            &["Mọi xử lý chạy cục bộ", "không bao giờ được tải lên"],
        ),
    ];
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
        for (_, markers) in capture_markers.iter() {
            for marker in markers.iter() {
                assert!(
                    !body.contains(marker),
                    "overbroad claim rendered on {prefix}/docs/capture: {marker:?}"
                );
            }
        }
    }
    // The macOS platform-speech exception must be spelled out where the docs
    // describe capture privacy (EN is the canonical wording).
    let (_, capture_en) = get("/docs/capture").await;
    assert!(
        capture_en.contains("built into macOS"),
        "the capture docs must disclose the macOS platform speech recognizer"
    );
}
