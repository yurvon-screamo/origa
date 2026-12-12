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

use crate::domain::{NativeLanguage, PartOfSpeech, User, VocabularyCard, tokenize_text};
use crate::traits::UserRepository;
use crate::use_cases::CreateVocabularyCardUseCase;
use crate::use_cases::manual_form_decision::{
    DeckVerb, FormClass, classify_form, curated_pairs, parse_manual_form_pairs,
};
use crate::use_cases::tests::fixtures::{InMemoryUserRepository, real_dictionaries_or_skip};
use crate::use_cases::writing_forms::{lemma_primary_reading, lemma_readings};
use rstest::rstest;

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
async fn manual_form_table_574_rows_match_form_class_expectations() {
    // Arrange
    real_dictionaries_or_skip!();
    let rows = parse_manual_form_pairs(include_str!("../../manual_form_pairs.tsv"));
    assert_eq!(rows.len(), 574);

    let mut empty_creates = 0usize;
    let mut final_rows = 0usize;
    let mut dup_rows = 0usize;
    let mut registry_rows = 0usize;
    let mut independent_rows = 0usize;
    let mut no_translation_rows = 0usize;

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
        } else if prov == "erow/no-translation" {
            no_translation_rows += 1;
            assert!(
                with_deck.is_empty(),
                "e-row without translation must stay uncreated: {w} + {t}, created {with_deck:?}"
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
        } else if prov == "independent" {
            independent_rows += 1;
            // Независимая строка: слово колоды на результат не влияет —
            // создаётся то же, что на пустой колоде. Реестр по кане
            // впереди классов: на ключах реестра — статья X.
            let registry_article = curated_pairs()
                .iter()
                .find(|pair| &pair.typed_kana == t)
                .map(|pair| pair.article.clone());
            match registry_article {
                Some(article) => assert_eq!(
                    with_deck,
                    vec![article],
                    "independent row on registry kana must create article: {w} + {t}"
                ),
                None => assert_eq!(
                    with_deck, base_keys,
                    "independent row must match empty-deck base: {w} + {t} (X={x})"
                ),
            }
        }
    }

    // Assert
    assert_eq!(empty_creates, 444, "empty deck creates");
    assert_eq!(final_rows, 144, "final-form rows in no-dict provenance");
    assert_eq!(dup_rows, 41, "dup rows in no-dict provenance");
    assert_eq!(registry_rows, 8, "registry rows");
    assert_eq!(
        independent_rows, 268,
        "independent rows in no-dict provenance"
    );
    assert_eq!(
        no_translation_rows, 67,
        "e-row no-translation rows in no-dict provenance"
    );
}

/// Чтения слова в прод-состоянии: живой `JmdictFurigana.txt`, sudachi-фолбэк.
fn prod_readings_of(
    dict: &crate::dictionary::furigana_dict::FuriganaDictionary,
    word: &str,
) -> Vec<String> {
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
}

/// Срез 0, прод-состояние: чистая классификация на чтениях живого
/// `JmdictFurigana.txt` с sudachi-фолбэком при пустых чтениях.
#[tokio::test]
async fn manual_form_prod_classification_counts() {
    // Arrange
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
    let prod_readings = |word: &str| prod_readings_of(&dict, word);

    let rows = parse_manual_form_pairs(include_str!("../../manual_form_pairs.tsv"));

    // Act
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

/// Многочтенийная лемма в прод-состоянии: оба чтения `入る` (`いる`/`はいる`
/// в живом JmdictFurigana.txt) — словарные чтения, не независимые строки.
#[tokio::test]
async fn manual_form_prod_classification_multi_reading_verb_readings_are_dictionary_readings() {
    // Arrange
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
    let deck_iru = vec![DeckVerb {
        lemma: "入る".to_string(),
        readings: prod_readings_of(&dict, "入る"),
    }];

    // Act & Assert
    for typed in ["いる", "はいる"] {
        assert_eq!(
            classify_form(typed, &deck_iru),
            FormClass::DictionaryReading,
            "prod reading of 入る: {typed}"
        );
    }
}

/// Срез 0, no-dict состояние: те же 574 чистым классификатором на
/// нативных чтениях. Расхождение с продом — ровно 28 строк.
#[tokio::test]
async fn manual_form_nodict_classification_counts() {
    // Arrange
    real_dictionaries_or_skip!();
    let rows = parse_manual_form_pairs(include_str!("../../manual_form_pairs.tsv"));
    // Act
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
    // Arrange
    real_dictionaries_or_skip!();

    // Act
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
    // Assert
    assert_eq!(final_created, 0);
    eprintln!("396 table: potential {potential_created_exact}/{potential_total} exact-created");
}

/// Реестр по набранной кане создаёт статью и на пустой колоде,
/// и при слове колоды рядом.
#[rstest]
#[case::makeru("巻く", "まける", "負ける")]
#[case::ireru("煎る", "いれる", "入れる")]
#[case::oreru("織る", "おれる", "折れる")]
#[case::shikeru("敷く", "しける", "湿気る")]
#[tokio::test]
async fn registry_kana_creates_article_on_empty_and_nonempty_deck(
    #[case] deck_word: &str,
    #[case] kana: &str,
    #[case] article: &str,
) {
    real_dictionaries_or_skip!();

    // Arrange
    let empty_repo = repo();
    let empty_uc = CreateVocabularyCardUseCase::new(&empty_repo);
    let deck_repo = repo();
    let deck_uc = CreateVocabularyCardUseCase::new(&deck_repo);
    let _ = deck_uc.execute(deck_word.to_string()).await.unwrap();

    // Act
    let on_empty = created_keys(&empty_uc, kana).await;
    let with_deck = created_keys(&deck_uc, kana).await;

    // Assert
    assert_eq!(on_empty, vec![article], "empty deck registry: {kana}");
    assert_eq!(
        with_deck,
        vec![article],
        "deck registry: {deck_word} + {kana}"
    );
}

/// Конечная форма известного глагола не заводит карточку —
/// включая санкционированные потери статьи.
#[rstest]
#[case::kaette("帰る", "かえって")]
#[case::neta("寝る", "ねた")]
#[case::utsurou("移る", "うつろう")]
#[case::mitai("見る", "みたい")]
#[case::matou("待つ", "まとう")]
#[case::yonda("読む", "よんだ")]
#[tokio::test]
async fn final_form_of_known_verb_skips_card_creation(#[case] known: &str, #[case] typed: &str) {
    real_dictionaries_or_skip!();

    // Arrange
    let r = repo();
    let uc = CreateVocabularyCardUseCase::new(&r);
    let _ = uc.execute(known.to_string()).await.unwrap();

    // Act
    let created = created_keys(&uc, typed).await;

    // Assert
    assert!(
        created.is_empty(),
        "final must skip: {known} + {typed} -> {created:?}"
    );
}

/// Точная статья рядом с известным словом по-прежнему создаётся:
/// потенциальная форма со словарным чтением и кана-статья как сегодня.
#[rstest]
#[case::naraberu("並ぶ", "ならべる", "並べる")]
#[case::kakeru("書く", "かける", "かける")]
#[case::toreru("取る", "とれる", "とれる")]
#[case::kinu("絹", "きのう", "昨日")]
#[tokio::test]
async fn exact_article_next_to_known_word_still_creates_card(
    #[case] known: &str,
    #[case] typed: &str,
    #[case] expected_key: &str,
) {
    real_dictionaries_or_skip!();

    // Arrange
    let r = repo();
    let uc = CreateVocabularyCardUseCase::new(&r);
    let _ = uc.execute(known.to_string()).await.unwrap();

    // Act
    let created = created_keys(&uc, typed).await;

    // Assert
    assert_eq!(
        created,
        vec![expected_key],
        "exact article must create: {known} + {typed}"
    );
}

/// Формы многочтенийного глагола не заводят чужую карточку.
#[tokio::test]
async fn multi_reading_verb_forms_skip_card_creation() {
    real_dictionaries_or_skip!();

    // Arrange
    let r = repo();
    let uc = CreateVocabularyCardUseCase::new(&r);
    let _ = uc.execute("入る".to_string()).await.unwrap();

    // Act & Assert — в нативном контуре словарь фуриганы не установлен,
    // `lemma_readings(入る)` даёт только はいる; чтение いる пинится на
    // прод-классификации ниже (tester, uwuwu#1795).
    for typed in ["はいる", "はいって"] {
        let created = created_keys(&uc, typed).await;
        assert!(
            created.is_empty(),
            "入る form must skip: {typed} -> {created:?}"
        );
    }
}

/// Повторный ввод реестровой каны (двойной клик пользователя) не плодит
/// вторую карточку: вторая попытка уходит в skipped_duplicates.
#[tokio::test]
async fn registry_kana_entered_twice_creates_article_only_once() {
    real_dictionaries_or_skip!();

    // Arrange
    let r = repo();
    let uc = CreateVocabularyCardUseCase::new(&r);

    // Act — first entry
    let first = uc.execute("まける".to_string()).await.unwrap();
    let first_keys: Vec<String> = first
        .created_cards
        .iter()
        .map(|sc| sc.card().content_key().to_string())
        .collect();

    // Act — second entry of the same kana
    let res = uc.execute("まける".to_string()).await.unwrap();

    // Assert
    assert_eq!(
        first_keys,
        vec!["負ける".to_string()],
        "first entry creates the article"
    );
    assert!(
        res.created_cards.is_empty(),
        "second entry must not recreate"
    );
    assert_eq!(
        res.skipped_duplicates,
        vec!["まける".to_string()],
        "second entry is reported as a duplicate skip of the typed kana"
    );
    let user = r
        .get_current_user()
        .await
        .unwrap()
        .expect("current user exists");
    assert_eq!(user.knowledge_set().study_cards().len(), 1);
}

/// Реестровая кана при уже лежащей в колоде статье реестра не заводит
/// вторую карточку и не создаёт чужую статью анализа.
#[tokio::test]
async fn registry_kana_with_article_already_in_deck_creates_no_second_card() {
    real_dictionaries_or_skip!();

    // Arrange
    let r = repo();
    let uc = CreateVocabularyCardUseCase::new(&r);
    let _ = uc.execute("負ける".to_string()).await.unwrap();

    // Act
    let res = uc.execute("まける".to_string()).await.unwrap();

    // Assert
    assert!(res.created_cards.is_empty(), "article already in deck");
    assert_eq!(res.skipped_duplicates, vec!["まける".to_string()]);
    let user = r
        .get_current_user()
        .await
        .unwrap()
        .expect("current user exists");
    assert_eq!(user.knowledge_set().study_cards().len(), 1);
}

/// Ввод с пробелами по краям — обычный пользовательский шум: реестр
/// по набранной кане срабатывает после trim.
#[tokio::test]
async fn registry_kana_with_surrounding_whitespace_creates_article() {
    real_dictionaries_or_skip!();

    // Arrange
    let r = repo();
    let uc = CreateVocabularyCardUseCase::new(&r);

    // Act
    let created = created_keys(&uc, " まける ").await;

    // Assert
    assert_eq!(created, vec!["負ける"]);
}

/// Каждая статья реестра имеет перевод на всех четырёх родных языках:
/// дрейф корпуса по одному языку краснеет здесь, а не уходит в тихий
/// warn-фолбэк реестра в проде.
#[tokio::test]
async fn registry_articles_have_translation_in_every_native_language() {
    real_dictionaries_or_skip!();

    // Arrange
    let articles: Vec<String> = {
        let mut set = std::collections::HashSet::new();
        for pair in curated_pairs() {
            set.insert(pair.article);
        }
        set.into_iter().collect()
    };
    assert_eq!(articles.len(), 4, "registry articles: {articles:?}");

    // Act & Assert
    for lang in [
        NativeLanguage::Russian,
        NativeLanguage::English,
        NativeLanguage::Korean,
        NativeLanguage::Vietnamese,
    ] {
        for article in &articles {
            assert!(
                VocabularyCard::from_known_word(article, &lang).is_ok(),
                "registry article {article} must have a {lang:?} translation"
            );
        }
    }
}
