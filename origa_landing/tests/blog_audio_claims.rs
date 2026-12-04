//! Audio-claim gates for blog content: the articles must distinguish
//! on-device OCR and audio-file transcription from live microphone
//! recognition through the platform speech service (ADR-035 matrix).
//! Text copied from the policy/docs fix must not drift back into the blog.

#![cfg(feature = "ssr")]

use std::fs;
use std::path::PathBuf;

use http::StatusCode;
use serde_json::Value;

use common::get;

mod common;

const LOCALES: &[&str] = &["en", "ru", "ja", "ko", "vi"];
const SCOPED_SLUGS: &[&str] = &[
    "best-japanese-learning-app-offline",
    "japanese-ai-tutor",
    "anki-alternative-japanese",
    "best-japanese-learning-app",
];
const MAIN_SLUGS: &[&str] = &["best-japanese-learning-app-offline", "japanese-ai-tutor"];

const FORBIDDEN_CLAIMS: &[(&str, &[&str])] = &[
    (
        "en",
        &[
            "speech-to-text for adding cards from audio also runs locally",
            "without sending the audio to a server",
            "all run on-device",
            "speech-to-text models run locally",
            "speech recognition models run locally",
        ],
    ),
    (
        "ru",
        &[
            "из аудио — тоже локально",
            "без отправки аудио на сервер",
            "всё на устройстве",
            "локальный speech-to-text",
            "локальный stt",
            "модели ocr и распознавания речи работают локально",
        ],
    ),
    (
        "ja",
        &[
            "音声からのカード追加の音声認識もローカルで動きます",
            "音声をサーバーに送らずにカードを追加します",
            "すべて端末上で動きます",
            "ローカル音声認識（whisper）",
            "ocrと音声認識モデルはローカルで動作する",
        ],
    ),
    (
        "ko",
        &[
            "오디오에서 카드를 추가하기 위한 stt도 로컬로 실행됩니다",
            "오디오를 서버로 보내지 않고 카드를 추가합니다",
            "모두 온디바이스에서 실행됩니다",
            "로컬 stt(whisper)",
            "ocr 및 음성 인식 모델이 로컬에서 실행",
        ],
    ),
    (
        "vi",
        &[
            "stt để thêm thẻ từ âm thanh cũng chạy cục bộ",
            "thêm thẻ từ âm thanh mà không gửi âm thanh đến máy chủ",
            "đều chạy trên thiết bị",
            "stt cục bộ (whisper)",
            "các mô hình ocr và nhận dạng giọng nói chạy cục bộ",
        ],
    ),
];

const REQUIRED_MARKERS: &[(&str, &[&str])] = &[
    ("en", &["live microphone", "audio-file"]),
    ("ru", &["живой микрофон", "аудиофайл"]),
    ("ja", &["ライブマイク", "音声ファイル"]),
    ("ko", &["실시간 마이크", "오디오 파일"]),
    ("vi", &["microphone trực tiếp", "tệp âm thanh"]),
];

fn read_rel(rel: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

fn forbidden_for(locale: &str) -> &'static [&'static str] {
    FORBIDDEN_CLAIMS
        .iter()
        .find(|(code, _)| *code == locale)
        .map(|(_, patterns)| *patterns)
        .unwrap_or_else(|| panic!("no claim inventory for locale {locale}"))
}

#[test]
fn articles_drop_false_offline_and_local_stt_promises() {
    for locale in LOCALES {
        let claims = forbidden_for(locale);
        for slug in SCOPED_SLUGS {
            let article = read_rel(&format!("content/blog/{locale}/{slug}.md")).to_lowercase();
            for claim in claims {
                assert!(
                    !article.contains(claim),
                    "{locale}/{slug} still promises: {claim}"
                );
            }
        }
    }
}

#[test]
fn articles_disclose_the_platform_asr_matrix() {
    for locale in LOCALES {
        for slug in MAIN_SLUGS {
            let article = read_rel(&format!("content/blog/{locale}/{slug}.md")).to_lowercase();
            for marker in ["macos", "apple", "google"] {
                assert!(
                    article.contains(marker),
                    "{locale}/{slug} must disclose {marker}"
                );
            }
        }

        let markers = REQUIRED_MARKERS
            .iter()
            .find(|(code, _)| *code == *locale)
            .map(|(_, values)| *values)
            .unwrap_or_else(|| panic!("no marker inventory for locale {locale}"));
        for slug in MAIN_SLUGS {
            let article = read_rel(&format!("content/blog/{locale}/{slug}.md")).to_lowercase();
            for marker in markers {
                assert!(
                    article.contains(&marker.to_lowercase()),
                    "{locale}/{slug} must distinguish {marker}"
                );
            }
        }
    }
}

#[test]
fn blog_ledger_matches_the_platform_asr_matrix() {
    let ledger: Value =
        serde_json::from_str(&read_rel("content/blog/.factcheck.json")).expect("valid ledger");
    let claims = ledger["claims"].as_array().expect("claims array");

    for claim in claims {
        let text = claim["claim"].as_str().unwrap_or_default();
        assert!(
            !text.contains("STT models run locally"),
            "ledger still verifies the false claim: {text}"
        );
    }

    let audio_claim = claims
        .iter()
        .find(|claim| {
            claim["claim"]
                .as_str()
                .is_some_and(|text| text.contains("audio-file transcription"))
        })
        .expect("ledger must verify the scoped audio claim");
    let text = audio_claim["claim"].as_str().expect("claim text");
    for marker in ["macOS", "Apple", "Google", "on-device"] {
        assert!(text.contains(marker), "ledger claim must state {marker}");
    }
}

#[test]
fn llms_txt_drops_the_fully_offline_promise() {
    let text = read_rel("public/llms.txt").to_lowercase();
    assert!(
        !text.contains("fully offline"),
        "llms.txt must not promise full offline work"
    );
    for marker in ["macos", "apple", "google"] {
        assert!(
            text.contains(marker),
            "llms.txt must disclose {marker}"
        );
    }
}

#[tokio::test]
async fn rendered_articles_disclose_the_platform_asr_matrix() {
    for locale in LOCALES {
        let prefix = if *locale == "en" {
            String::new()
        } else {
            format!("/{locale}")
        };
        for slug in MAIN_SLUGS {
            let (status, body) = get(&format!("{prefix}/blog/{slug}")).await;
            assert_eq!(status, StatusCode::OK, "{locale}/{slug} must render");
            for marker in ["macOS", "Apple"] {
                assert!(
                    body.contains(marker),
                    "rendered {locale}/{slug} must disclose {marker}"
                );
            }
        }
    }
}
