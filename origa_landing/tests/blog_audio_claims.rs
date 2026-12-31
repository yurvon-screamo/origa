//! Audio-claim gates for blog content: the articles must distinguish
//! on-device OCR and audio-file transcription from live microphone
//! recognition through the platform speech service (ADR-035 matrix).
//! Text copied from the policy/docs fix must not drift back into the blog.

#![cfg(feature = "ssr")]
// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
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
            "a live microphone uses the operating system's speech service",
            "a live microphone uses the platform speech service",
            "live microphone always uses",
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
            "живой микрофон использует сервис распознавания речи ос",
            "живой микрофон использует сервис ос",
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
            "ライブマイクはosの音声認識サービスを使用します",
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
            "실시간 마이크는 os 음성 인식 서비스를 사용합니다",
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
            "microphone trực tiếp dùng dịch vụ nhận dạng giọng nói của hệ điều hành",
            "microphone trực tiếp dùng dịch vụ os",
        ],
    ),
];

/// Absolute offline promises contradict the platform-service paths disclosed
/// in the same article. Each entry is a fragment from a promise that has
/// actually shipped; the test holds the whole class, not one known instance.
const ABSOLUTE_OFFLINE_CLAIMS: &[(&str, &[&str])] = &[
    (
        "en",
        &[
            "all of origa works",
            "no feature in origa's normal flow",
            "everything else works without",
            "the whole feature set",
        ],
    ),
    (
        "ru",
        &[
            "весь функционал origa работает",
            "нет функции, требующей интернет",
            "всё остальное работает без",
        ],
    ),
    (
        "ja",
        &[
            "origaのすべてがそこで動きます",
            "接続を必要とする機能はありません",
            "それ以外はすべて接続なしで動きます",
        ],
    ),
    (
        "ko",
        &[
            "origa의 전체 기능 세트가 작동합니다",
            "인터넷 연결을 요구하는 기능은 없습니다",
            "나머지는 없이 작동합니다",
        ],
    ),
    (
        "vi",
        &[
            "toàn bộ tính năng của origa hoạt động",
            "đòi hỏi kết nối internet",
            "mọi thứ khác hoạt động không cần",
        ],
    ),
];

const AI_LAYER_MARKERS: &[(&str, &str)] = &[
    ("en", "4. **offline ai.**"),
    ("ru", "4. **офлайн-ai.**"),
    ("ja", "4. **オフラインai。**"),
    ("ko", "4. **오프라인 ai.**"),
    ("vi", "4. **ai ngoại tuyến.**"),
];

const CONTENT_LAYER_MARKERS: &[(&str, &str)] = &[
    ("en", "3. **offline content creation.**"),
    ("ru", "3. **офлайн-создание контента.**"),
    ("ja", "3. **オフラインコンテンツ作成。**"),
    ("ko", "3. **오프라인 콘텐츠 생성.**"),
    ("vi", "3. **tạo nội dung ngoại tuyến.**"),
];

const SYSTEM_SERVICE_MARKERS: &[(&str, &[&str])] = &[
    ("en", &["system service", "system speech service"]),
    ("ru", &["системный сервис"]),
    ("ja", &["システムサービス"]),
    ("ko", &["시스템 서비스"]),
    ("vi", &["dịch vụ hệ thống"]),
];

const SCOPED_FILE_ASR_LINES: &[(&str, &str, &str)] = &[
    ("en", "- **local ai has limits.**", "japanese-ai-tutor"),
    (
        "en",
        "for ocr and on-device audio-file stt",
        "japanese-ai-tutor",
    ),
    (
        "en",
        "- **battery and cpu.**",
        "best-japanese-learning-app-offline",
    ),
    (
        "ru",
        "- **у локального ai есть пределы.**",
        "japanese-ai-tutor",
    ),
    (
        "ru",
        "для ocr и расшифровки аудиофайлов на устройстве",
        "japanese-ai-tutor",
    ),
    (
        "ru",
        "- **батарея и cpu.**",
        "best-japanese-learning-app-offline",
    ),
    (
        "ja",
        "- **ローカルaiには限界があります。**",
        "japanese-ai-tutor",
    ),
    (
        "ja",
        "違います。端末上のocrと音声ファイルの文字起こし",
        "japanese-ai-tutor",
    ),
    (
        "ja",
        "- **バッテリーとcpu。**",
        "best-japanese-learning-app-offline",
    ),
    (
        "ko",
        "- **로컬 ai에는 한계가 있습니다.**",
        "japanese-ai-tutor",
    ),
    (
        "ko",
        "전형적인 일본어 입력에 대한 ocr과 온디바이스 오디오 파일 받아쓰기",
        "japanese-ai-tutor",
    ),
    (
        "ko",
        "- **배터리와 cpu.**",
        "best-japanese-learning-app-offline",
    ),
    ("vi", "- **ai cục bộ có giới hạn.**", "japanese-ai-tutor"),
    (
        "vi",
        "với ocr và phiên âm tệp âm thanh trên thiết bị",
        "japanese-ai-tutor",
    ),
    (
        "vi",
        "- **pin và cpu.**",
        "best-japanese-learning-app-offline",
    ),
];

const READMES: &[(&str, &str, &str)] = &[
    ("../README.md", "live speech recognition", "whisper wasm"),
    ("../README.ru.md", "живое распознавание", "локально"),
    ("../README.ko.md", "실시간 음성 인식", "whisper wasm"),
    (
        "../README.vi.md",
        "nhận dạng giọng nói trực tiếp",
        "whisper wasm",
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

/// Assertions must land on the authoritative line, not on a neighbouring
/// line that happens to mention the same platform or service.
fn line_with<'a>(text: &'a str, marker: &str) -> &'a str {
    text.lines()
        .find(|line| line.contains(marker))
        .unwrap_or_else(|| panic!("no line containing {marker}"))
}

fn forbidden_for(locale: &str) -> &'static [&'static str] {
    FORBIDDEN_CLAIMS
        .iter()
        .find(|(code, _)| *code == locale)
        .map(|(_, patterns)| *patterns)
        .unwrap_or_else(|| panic!("no claim inventory for locale {locale}"))
}

fn absolute_for(locale: &str) -> &'static [&'static str] {
    ABSOLUTE_OFFLINE_CLAIMS
        .iter()
        .find(|(code, _)| *code == locale)
        .map(|(_, patterns)| *patterns)
        .unwrap_or_else(|| panic!("no offline inventory for locale {locale}"))
}

fn ai_layer_marker(locale: &str) -> &'static str {
    AI_LAYER_MARKERS
        .iter()
        .find(|(code, _)| *code == locale)
        .map(|(_, marker)| *marker)
        .unwrap_or_else(|| panic!("no offline-AI marker for locale {locale}"))
}

fn content_layer_marker(locale: &str) -> &'static str {
    CONTENT_LAYER_MARKERS
        .iter()
        .find(|(code, _)| *code == locale)
        .map(|(_, marker)| *marker)
        .unwrap_or_else(|| panic!("no content-layer marker for locale {locale}"))
}

fn system_service_markers(locale: &str) -> &'static [&'static str] {
    SYSTEM_SERVICE_MARKERS
        .iter()
        .find(|(code, _)| *code == locale)
        .map(|(_, markers)| *markers)
        .unwrap_or_else(|| panic!("no system-service markers for locale {locale}"))
}

fn has_system_service(locale: &str, line: &str) -> bool {
    system_service_markers(locale)
        .iter()
        .any(|marker| line.contains(marker))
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
fn articles_drop_absolute_offline_promises() {
    for locale in LOCALES {
        let claims = absolute_for(locale);
        for slug in SCOPED_SLUGS {
            let article = read_rel(&format!("content/blog/{locale}/{slug}.md")).to_lowercase();
            for claim in claims {
                assert!(
                    !article.contains(claim),
                    "{locale}/{slug} still promises full offline capability: {claim}"
                );
            }
        }
    }
}

#[test]
fn scoped_file_asr_lines_keep_the_macos_exception() {
    for (locale, marker, slug) in SCOPED_FILE_ASR_LINES {
        let article = read_rel(&format!("content/blog/{locale}/{slug}.md")).to_lowercase();
        let line = line_with(&article, marker);
        assert!(
            line.contains("macos") && has_system_service(locale, line),
            "{locale}/{slug} file-ASR line must keep the macOS exception: {line}"
        );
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
            if *slug == "best-japanese-learning-app-offline" {
                let layer3 = line_with(&article, content_layer_marker(locale));
                assert!(
                    layer3.contains("macos") && has_system_service(locale, layer3),
                    "{locale}/{slug} content layer must scope file ASR: {layer3}"
                );
                let ai_layer = line_with(&article, ai_layer_marker(locale));
                assert!(
                    ai_layer.contains("macos") && has_system_service(locale, ai_layer),
                    "{locale}/{slug} AI layer must scope file ASR: {ai_layer}"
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
        assert!(text.contains(marker), "llms.txt must disclose {marker}");
    }
}

#[test]
fn marketing_docs_keep_the_platform_asr_scoping() {
    let positioning = read_rel("../docs/marketing/product-positioning.md").to_lowercase();
    let autonomy = line_with(&positioning, "автономность:");
    assert!(
        autonomy.contains("macos/ios/android") && autonomy.contains("локально"),
        "autonomy line must scope the microphone path: {autonomy}"
    );

    let objections = read_rel("../docs/marketing/playbooks/objections-handling.md").to_lowercase();
    let answer = line_with(&objections, "> исходный код на github под bsl");
    assert!(
        !answer.contains("единственные сетевые вызовы"),
        "objection answer must not claim CDN-only network traffic: {answer}"
    );
    for marker in ["cdn", "trailbase", "sentry", "umami"] {
        assert!(
            answer.contains(marker),
            "answer must declare {marker}: {answer}"
        );
    }
    let whisper_answer = line_with(&objections, "cer whisper на японском");
    assert!(
        whisper_answer.contains("macos/ios/android") && whisper_answer.contains("локально"),
        "Whisper answer must scope the live path: {whisper_answer}"
    );

    let seo = read_rel("../docs/marketing/strategies/seo-authority-playbook.md").to_lowercase();
    let title = line_with(&seo, "черновик тайтла");
    assert!(
        title.contains("offline-first") && !title.contains("runs fully offline"),
        "HN title must keep the scoped offline claim: {title}"
    );

    let distribution =
        read_rel("../docs/marketing/strategies/origa-distribution-platforms.md").to_lowercase();
    let pitch = line_with(&distribution, "2. audio-file transcription");
    assert!(
        pitch.contains("macos") && pitch.contains("whisper"),
        "pitch must scope audio transcription: {pitch}"
    );
    assert!(
        !distribution.contains("local stt (whisper) for pronunciation feedback"),
        "pitch template must not declare unconditional local STT feedback"
    );
    let listing = line_with(&distribution, "подходит под секцию offline-first tools");
    assert!(
        listing.contains("кроме macos")
            && listing.contains("macos/ios/android")
            && listing.contains("whisper wasm"),
        "listing template must scope file and live paths: {listing}"
    );

    let notes = read_rel("../marketing/en/product-notes.md").to_lowercase();
    assert!(
        !notes.contains("all ai on-device"),
        "product facts must not promise all AI on-device"
    );
    let facts = line_with(&notes, "- ocr on-device;");
    assert!(
        facts.contains("macos")
            && facts.contains("macos/ios/android")
            && facts.contains("whisper wasm"),
        "product facts must scope file and live paths: {facts}"
    );
}

#[test]
fn canonical_docs_match_the_live_asr_paths() {
    for (path, marker, local) in READMES {
        let readme = read_rel(path).to_lowercase();
        let lines: Vec<&str> = readme.lines().collect();
        let mut found = false;
        for (index, line) in lines.iter().enumerate() {
            if !line.contains(marker) {
                continue;
            }
            found = true;
            assert!(
                line.contains("macos/ios/android"),
                "{path} live-recognition line must scope platforms: {line}"
            );
            // RU wraps the sentence; the local path may be on the next line.
            let paragraph = format!("{} {}", line, lines.get(index + 1).copied().unwrap_or(""));
            assert!(
                paragraph.contains(local),
                "{path} live-recognition paragraph must keep the local path: {paragraph}"
            );
        }
        assert!(found, "{path} must contain {marker}");
    }

    let adr = read_rel("../docs/decisions/ADR-035-device-ai-apis-primary-with-fallback.md")
        .to_lowercase();
    let web_row = line_with(&adr, "| web");
    assert!(
        web_row.contains("whisper wasm") && !web_row.contains("file only"),
        "ADR web live-ASR row must match the code: {web_row}"
    );
    let web_note = line_with(&adr, "web live-microphone asr runs locally");
    assert!(
        web_note.contains("whisper wasm"),
        "ADR web note must keep the local path: {web_note}"
    );
}

#[tokio::test]
async fn rendered_articles_disclose_the_platform_asr_matrix() {
    for locale in LOCALES {
        let prefix = if *locale == "en" {
            String::new()
        } else {
            format!("/{locale}")
        };
        // Every locale renders its own article: markers and absolute-claim
        // inventory follow the requested locale, not the EN fallback.
        let markers = REQUIRED_MARKERS
            .iter()
            .find(|(code, _)| *code == *locale)
            .map(|(_, values)| *values)
            .unwrap_or_else(|| panic!("no marker inventory for locale {locale}"));
        for slug in MAIN_SLUGS {
            let (status, body) = get(&format!("{prefix}/blog/{slug}")).await;
            assert_eq!(status, StatusCode::OK, "{locale}/{slug} must render");
            assert!(
                !body.contains(r#"name="robots" content="noindex"#),
                "{locale}/{slug} must render natively without noindex"
            );
            let rendered = body.to_lowercase();
            for marker in ["macos", "apple", "google"] {
                assert!(
                    rendered.contains(marker),
                    "rendered {locale}/{slug} must disclose {marker}"
                );
            }
            for marker in markers {
                assert!(
                    rendered.contains(&marker.to_lowercase()),
                    "rendered {locale}/{slug} must distinguish {marker}"
                );
            }
            for claim in absolute_for(locale) {
                assert!(
                    !rendered.contains(claim),
                    "rendered {locale}/{slug} still promises full offline: {claim}"
                );
            }
        }
    }
}

/// uwuwu#3330: the canonical numbers (corpus count: ~99K words in four
/// languages, 675 grammar rules; 200K+ phrases by the owner's word) and the
/// scoped offline promise live in llms.txt and every README. The retired
/// wiki numbers (97.5K, 720 rules) must not come back. By the owner's word
/// of 2026-12-29 the opening is the product (learn Japanese from what you
/// read, watch and listen to); the dictionaries and numbers are proof and
/// come after it.
#[test]
fn llms_txt_and_readmes_carry_the_canon_numbers() {
    // (path, corpus numbers, scoped offline, product lead, dictionary word)
    let cases: &[(&str, &[&str], &str, &str, &str)] = &[
        (
            "public/llms.txt",
            &["~99k words", "675 grammar", "200k+ phrases"],
            "review and dictionaries work offline",
            "learning japanese from what you read",
            "dictionar",
        ),
        (
            "../README.md",
            &["~99k words", "675 grammar rules", "200k+ phrases"],
            "review and dictionaries work offline",
            "learning japanese from what you read",
            "dictionar",
        ),
        (
            "../README.ru.md",
            &["~99 тыс. слов", "675 правил", "200 000+ фраз"],
            "повторение и словари работают офлайн",
            "учить японский из того",
            "словар",
        ),
        (
            "../README.ko.md",
            &["약 9만 9천", "675개 문법 규칙", "20만+ 문장"],
            "복습과 사전은 오프라인",
            "읽고, 보고, 듣는 것으로",
            "사전",
        ),
        (
            "../README.vi.md",
            &["~99 nghìn", "675 quy tắc", "200k+ câu"],
            "ôn tập và từ điển hoạt động ngoại tuyến",
            "học tiếng nhật từ những gì",
            "từ điển",
        ),
    ];
    for (path, numbers, offline, lead, dictionary) in cases {
        let text = read_rel(path).to_lowercase();
        for marker in *numbers {
            assert!(text.contains(marker), "{path} must carry {marker:?}");
        }
        assert!(
            text.contains(offline),
            "{path} must scope offline to review and dictionaries"
        );
        let (product_at, dictionary_at) = match (text.find(lead), text.find(dictionary)) {
            (Some(p), Some(d)) => (p, d),
            _ => panic!("{path} must name the product lead {lead:?} and its dictionaries"),
        };
        assert!(
            product_at < dictionary_at,
            "{path} must open with the product, dictionaries after it"
        );
        for stale in ["720 rules", "720 правил", "720개", "97.5k", "97,5 тыс"] {
            assert!(
                !text.contains(stale),
                "{path} still carries the retired number {stale:?}"
            );
        }
    }
}
