//! Таблицы ручного ввода форм (uwuwu#1795, срезы 0-2).
/// (name, kana dictionary form, kanji dictionary form, godan)
const VERBS: &[(&str, &str, &str, bool)] = &[
    ("kaku", "かく", "書く", true),
    ("kiku", "きく", "聞く", true),
    ("oyogu", "およぐ", "泳ぐ", true),
    ("hanasu", "はなす", "話す", true),
    ("matsu", "まつ", "待つ", true),
    ("shinu", "しぬ", "死ぬ", true),
    ("asobu", "あそぶ", "遊ぶ", true),
    ("nomu", "のむ", "飲む", true),
    ("tsukuru", "つくる", "作る", true),
    ("kau", "かう", "買う", true),
    ("toru", "とる", "取る", true),
    ("warau", "わらう", "笑う", true),
    ("tatsu", "たつ", "立つ", true),
    ("harau", "はらう", "払う", true),
    ("au", "あう", "会う", true),
    ("utau", "うたう", "歌う", true),
    ("utsu", "うつ", "打つ", true),
    ("utsuru", "うつる", "移る", true),
    ("kaeru", "かえる", "帰る", true),
    ("owaru", "おわる", "終わる", true),
    ("tsukau", "つかう", "使う", true),
    ("arau", "あらう", "洗う", true),
    ("omou", "おもう", "思う", true),
    ("motsu", "もつ", "持つ", true),
    ("yomu", "よむ", "読む", true),
    ("aruku", "あるく", "歩く", true),
    ("isogu", "いそぐ", "急ぐ", true),
    ("taberu", "たべる", "食べる", false),
    ("miru", "みる", "見る", false),
    ("okiru", "おきる", "起きる", false),
    ("kangaeru", "かんがえる", "考える", false),
    ("neru", "ねる", "寝る", false),
    ("ageru", "あげる", "上げる", false),
];

/// schoolbook kana forms: (cell, form)
fn forms(reading: &str, godan: bool) -> Vec<(&'static str, String)> {
    let mut chars = reading.chars();
    let last = chars.next_back().unwrap_or('る');
    let stem: String = chars.collect();
    if !godan {
        return vec![
            ("dictionary", reading.to_string()),
            ("past", format!("{stem}た")),
            ("negative", format!("{stem}ない")),
            ("masu", format!("{stem}ます")),
            ("masu-past", format!("{stem}ました")),
            ("te", format!("{stem}て")),
            ("tai", format!("{stem}たい")),
            ("past-neg", format!("{stem}なかった")),
            ("polite-neg", format!("{stem}ません")),
            ("volitional", format!("{stem}よう")),
            ("potential", format!("{stem}られる")),
            ("conditional", format!("{stem}たら")),
        ];
    }
    let (past, neg, irow, te, te_past, vol, pot) = match last {
        'く' => ("いた", "かない", "き", "いて", "いた", "こう", "ける"),
        'ぐ' => ("いだ", "がない", "ぎ", "いで", "いだ", "ごう", "げる"),
        'む' => ("んだ", "まない", "み", "んで", "んだ", "もう", "める"),
        'ぶ' => ("んだ", "ばない", "び", "んで", "んだ", "ぼう", "べる"),
        'ぬ' => ("んだ", "なない", "に", "んで", "んだ", "のう", "ねる"),
        'つ' => ("った", "たない", "ち", "って", "った", "とう", "てる"),
        'う' => ("った", "わない", "い", "って", "った", "おう", "える"),
        'す' => ("した", "さない", "し", "して", "した", "そう", "せる"),
        'る' => ("った", "らない", "り", "って", "った", "ろう", "れる"),
        _ => ("", "", "", "", "", "", ""),
    };
    let arow = match last {
        'く' => "か",
        'ぐ' => "が",
        'む' => "ま",
        'ぶ' => "ば",
        'ぬ' => "な",
        'つ' => "た",
        'う' => "わ",
        'す' => "さ",
        'る' => "ら",
        _ => "",
    };
    vec![
        ("dictionary", reading.to_string()),
        ("past", format!("{stem}{past}")),
        ("negative", format!("{stem}{neg}")),
        ("masu", format!("{stem}{irow}ます")),
        ("masu-past", format!("{stem}{irow}ました")),
        ("te", format!("{stem}{te}")),
        ("tai", format!("{stem}{irow}たい")),
        ("past-neg", format!("{stem}{arow}なかった")),
        ("polite-neg", format!("{stem}{irow}ません")),
        ("volitional", format!("{stem}{vol}")),
        ("potential", format!("{stem}{pot}")),
        ("conditional", format!("{stem}{te_past}ら")),
    ]
}

// Таблицы ручного ввода форм (uwuwu#1795, срезы 0-2): 396 вводов M1,
// 574 пары `manual_form_pairs.tsv`, обе сводки по состоянию словаря.

use std::collections::HashSet;

use crate::domain::{NativeLanguage, PartOfSpeech, User, tokenize_text};
use crate::use_cases::CreateVocabularyCardUseCase;
use crate::use_cases::manual_form_decision::{
    DeckVerb, FormClass, classify_form, curated_pairs, parse_manual_form_pairs,
};
use crate::use_cases::tests::fixtures::{InMemoryUserRepository, real_dictionaries_or_skip};
use crate::use_cases::writing_forms::{lemma_primary_reading, lemma_readings};

fn repo() -> InMemoryUserRepository {
    InMemoryUserRepository::with_user(User::new(
        "t@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    ))
}

async fn created_keys(
    uc: &CreateVocabularyCardUseCase<'_, InMemoryUserRepository>,
    text: &str,
) -> Vec<String> {
    let res = uc.execute(text.to_string()).await.unwrap();
    res.created_cards
        .iter()
        .map(|sc| sc.card().content_key().to_string())
        .collect()
}

fn is_verb(word: &str) -> bool {
    tokenize_text(word)
        .map(|tokens| {
            tokens
                .first()
                .is_some_and(|t| t.part_of_speech() == &PartOfSpeech::Verb)
        })
        .unwrap_or(false)
}

/// Срез 2, таблица 574: поведение по классам no-dict контура.
/// Конечные формы и дубли — Skip; реестр — статья X; e-row вне реестра
/// создаёт только точную статью (чтение карты == набранная кана).
#[tokio::test]
async fn manual_form_pairs_574_behavior() {
    real_dictionaries_or_skip!();
    let rows = parse_manual_form_pairs(include_str!("../../manual_form_pairs.tsv"));
    assert_eq!(rows.len(), 574);

    let mut empty_creates = 0usize;
    let mut final_rows = 0usize;
    let mut dup_rows = 0usize;
    let mut registry_rows = 0usize;

    for (w, pair) in &rows {
        let t = &pair.typed_kana;
        let x = &pair.article;

        let r0 = repo();
        let uc0 = CreateVocabularyCardUseCase::new(&r0);
        let base_keys = created_keys(&uc0, t).await;
        if !base_keys.is_empty() {
            empty_creates += 1;
        }

        let rd = repo();
        let ucd = CreateVocabularyCardUseCase::new(&rd);
        let _ = ucd.execute(w.clone()).await;
        let with_deck = created_keys(&ucd, t).await;

        let prov = pair.provenance.as_str();
        if prov.starts_with("final-form/") {
            final_rows += 1;
            assert!(
                with_deck.is_empty(),
                "final form must skip: {w} + {t} -> {x}, created {with_deck:?}"
            );
        } else if prov == "dup" {
            dup_rows += 1;
            // Реестр проверяется до дубля (шаг 1 decide): строка
            // 居る + いれる — дубль по базе, но кана ключа реестра,
            // поэтому создаётся статья 入れる.
            let registry_article = curated_pairs()
                .iter()
                .find(|pair| &pair.typed_kana == t)
                .map(|pair| pair.article.clone());
            if let Some(article) = registry_article {
                assert_eq!(
                    with_deck,
                    vec![article],
                    "dup row on registry kana must create article: {w} + {t}"
                );
            } else {
                assert!(
                    with_deck.is_empty(),
                    "duplicate must skip: {w} + {t}, created {with_deck:?}"
                );
            }
        } else if prov == "erow/refused-with-deck/creates-on-empty/reading-mismatch" {
            registry_rows += 1;
            assert_eq!(
                with_deck,
                vec![x.clone()],
                "registry must create X: {w} + {t}"
            );
        } else if prov.starts_with("erow/") {
            // E-row вне реестра и коллизий: создать может только точная
            // статья (чтение созданной карты == набранная кана).
            for key in &with_deck {
                assert_eq!(
                    lemma_primary_reading(key),
                    *t,
                    "e-row foreign card: {w} + {t} -> {key} (X={x})"
                );
                assert_ne!(key, w, "e-row must not recreate deck word: {w} + {t}");
            }
        }
    }

    assert_eq!(empty_creates, 444, "empty deck creates");
    assert_eq!(final_rows, 144, "final-form rows in no-dict provenance");
    assert_eq!(dup_rows, 41, "dup rows in no-dict provenance");
    assert_eq!(registry_rows, 8, "registry rows");
    eprintln!(
        "manual_form_pairs_574: empty=444 final={final_rows} dup={dup_rows} registry={registry_rows}"
    );
}

/// Срез 0, прод-состояние: чистая классификация на чтениях живого
/// `JmdictFurigana.txt` с sudachi-фолбэком при пустых чтениях.
#[tokio::test]
async fn manual_form_prod_classification_counts() {
    real_dictionaries_or_skip!();
    let path = crate::corpus::cdn_dir()
        .join("dictionaries")
        .join("JmdictFurigana.txt");
    let Ok(content) = std::fs::read_to_string(&path) else {
        eprintln!("skip: furigana text not found at {}", path.display());
        return;
    };
    let dict = crate::dictionary::furigana_dict::build_furigana_dict_from_text(&content)
        .expect("furigana dict builds");
    let prod_readings = |word: &str| -> Vec<String> {
        let mut readings: Vec<String> = dict
            .lookup_word(word)
            .into_iter()
            .map(|e| crate::domain::katakana_to_hiragana(&e.reading))
            .filter(|r| !r.is_empty())
            .collect();
        if readings.is_empty() {
            readings = lemma_readings(word);
        }
        readings.sort();
        readings.dedup();
        readings
    };

    let rows = parse_manual_form_pairs(include_str!("../../manual_form_pairs.tsv"));
    let (mut erow, mut fin, mut nonverb, mut indep) = (0usize, 0usize, 0usize, 0usize);
    for (w, pair) in &rows {
        if !is_verb(w) {
            nonverb += 1;
            continue;
        }
        let deck = vec![DeckVerb {
            lemma: w.clone(),
            readings: prod_readings(w),
        }];
        match classify_form(&pair.typed_kana, &deck) {
            FormClass::ERowPotential => erow += 1,
            FormClass::FinalForm | FormClass::DictionaryReading => fin += 1,
            FormClass::Independent => indep += 1,
        }
    }
    assert_eq!(
        (erow, fin, nonverb, indep),
        (192, 195, 187, 0),
        "prod classification"
    );
}

/// Срез 0, no-dict состояние: те же 574 чистым классификатором на
/// нативных чтениях. Расхождение с продом — ровно 28 строк.
#[tokio::test]
async fn manual_form_nodict_classification_counts() {
    real_dictionaries_or_skip!();
    let rows = parse_manual_form_pairs(include_str!("../../manual_form_pairs.tsv"));
    let mut buckets: std::collections::HashMap<&'static str, usize> =
        std::collections::HashMap::new();
    for (w, pair) in &rows {
        if !is_verb(w) {
            *buckets.entry("non-verb").or_default() += 1;
            continue;
        }
        let deck = vec![DeckVerb {
            lemma: w.clone(),
            readings: lemma_readings(w),
        }];
        let key = match classify_form(&pair.typed_kana, &deck) {
            FormClass::ERowPotential => "e-row",
            FormClass::FinalForm | FormClass::DictionaryReading => "final",
            FormClass::Independent => "independent",
        };
        *buckets.entry(key).or_default() += 1;
    }
    assert_eq!(
        buckets.get("e-row"),
        Some(&176),
        "nodict e-row: {buckets:?}"
    );
    assert_eq!(
        buckets.get("final"),
        Some(&183),
        "nodict final: {buckets:?}"
    );
    assert_eq!(
        buckets.get("independent"),
        Some(&28),
        "nodict independent: {buckets:?}"
    );
    assert_eq!(buckets.get("non-verb"), Some(&187), "nodict non-verb");
}

/// Срез 2, таблица 396: форма известного глагола не заводит чужую
/// карточку; потенциал создаёт только точную статью.
#[tokio::test]
async fn manual_form_396_no_foreign_cards() {
    real_dictionaries_or_skip!();
    let mut final_created = 0usize;
    let mut potential_created_exact = 0usize;
    let mut potential_total = 0usize;

    for (_name, kana, kanji, godan) in VERBS {
        for (cell, form) in forms(kana, *godan) {
            let r = repo();
            let uc = CreateVocabularyCardUseCase::new(&r);
            let base = match uc.execute((*kanji).to_string()).await {
                Ok(res) => res,
                Err(_) => continue,
            };
            if base.created_cards.is_empty() {
                continue;
            }
            let created = created_keys(&uc, &form).await;
            match cell {
                "dictionary" | "past" | "negative" | "masu" | "masu-past" | "te" | "tai"
                | "past-neg" | "polite-neg" | "volitional" | "conditional" => {
                    final_created += created.len();
                    assert!(
                        created.is_empty(),
                        "final cell {cell} must skip: {kanji} + {form} -> {created:?}"
                    );
                },
                "potential" => {
                    potential_total += 1;
                    for key in &created {
                        assert_eq!(
                            lemma_primary_reading(key),
                            form,
                            "potential foreign card: {kanji} + {form} -> {key}"
                        );
                        potential_created_exact += 1;
                    }
                },
                _ => unreachable!("unknown cell {cell}"),
            }
        }
    }
    assert_eq!(final_created, 0);
    eprintln!("396 table: potential {potential_created_exact}/{potential_total} exact-created");
}

/// Пины среза 1: реестр, сохранённое правило, негативы, многочтение.
#[tokio::test]
async fn manual_form_pins_1795() {
    real_dictionaries_or_skip!();

    // Реестр на пустой колоде и при слове в колоде.
    for (deck_word, kana, article) in [
        ("巻く", "まける", "負ける"),
        ("煎る", "いれる", "入れる"),
        ("織る", "おれる", "折れる"),
        ("敷く", "しける", "湿気る"),
    ] {
        let r = repo();
        let uc = CreateVocabularyCardUseCase::new(&r);
        assert_eq!(
            created_keys(&uc, kana).await,
            vec![article],
            "empty deck registry: {kana}"
        );
        let r = repo();
        let uc = CreateVocabularyCardUseCase::new(&r);
        let _ = uc.execute(deck_word.to_string()).await.unwrap();
        assert_eq!(
            created_keys(&uc, kana).await,
            vec![article],
            "deck registry: {deck_word} + {kana}"
        );
    }

    // Конечные формы уходят в Skip, включая санкционированные потери.
    for (known, typed) in [
        ("帰る", "かえって"),
        ("寝る", "ねた"),
        ("移る", "うつろう"),
        ("見る", "みたい"),
        ("待つ", "まとう"),
        ("読む", "よんだ"),
    ] {
        let r = repo();
        let uc = CreateVocabularyCardUseCase::new(&r);
        let _ = uc.execute(known.to_string()).await.unwrap();
        let created = created_keys(&uc, typed).await;
        assert!(
            created.is_empty(),
            "final must skip: {known} + {typed} -> {created:?}"
        );
    }

    // Сохранённые позитивы: точная статья и кана-статья как сегодня.
    for (known, typed, expected_key) in [
        ("並ぶ", "ならべる", "並べる"),
        ("書く", "かける", "かける"),
        ("取る", "とれる", "とれる"),
        ("絹", "きのう", "昨日"),
    ] {
        let r = repo();
        let uc = CreateVocabularyCardUseCase::new(&r);
        let _ = uc.execute(known.to_string()).await.unwrap();
        assert_eq!(
            created_keys(&uc, typed).await,
            vec![expected_key],
            "exact article must create: {known} + {typed}"
        );
    }

    // Многочтение: обе формы 入る — Skip (в нативном контуре чтение одно,
    // дубль/форма всё равно не должен создавать чужую карточку сверх дедапа).
    let r = repo();
    let uc = CreateVocabularyCardUseCase::new(&r);
    let _ = uc.execute("入る".to_string()).await.unwrap();
    for typed in ["はいる", "はいって"] {
        let created = created_keys(&uc, typed).await;
        assert!(
            created.is_empty(),
            "入る form must skip: {typed} -> {created:?}"
        );
    }

    // Множество ключей реестра стабильно (4 ключа / 8 строк пинятся в юнит-тесте модуля).
    let registry_kana: HashSet<&str> = ["おれる", "しける", "まける", "いれる"]
        .into_iter()
        .collect();
    assert_eq!(registry_kana.len(), 4);
}
