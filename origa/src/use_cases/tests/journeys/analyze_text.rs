use rstest::rstest;

use crate::domain::{NativeLanguage, OrigaError, User};
use crate::use_cases::AnalyzeTextForCardsUseCase;
use crate::use_cases::tests::fixtures::{
    InMemoryUserRepository, create_test_vocab_card, real_dictionaries_or_skip,
};

#[tokio::test]
async fn analyze_text_finds_vocabulary_candidates() {
    real_dictionaries_or_skip!();

    let user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let repo = InMemoryUserRepository::with_user(user);
    let use_case = AnalyzeTextForCardsUseCase::new(&repo);

    let analysis = use_case
        .execute("私は猫が好きです。".to_string())
        .await
        .unwrap();

    assert!(!analysis.words.is_empty());
    assert!(analysis.total_found > 0);
    assert_eq!(analysis.total_found, analysis.words.len());
}

#[tokio::test]
async fn analyze_text_empty_returns_empty_analysis() {
    real_dictionaries_or_skip!();

    let user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let repo = InMemoryUserRepository::with_user(user);
    let use_case = AnalyzeTextForCardsUseCase::new(&repo);

    let analysis = use_case.execute("".to_string()).await.unwrap();

    assert!(analysis.words.is_empty());
    assert_eq!(analysis.total_found, 0);
    assert_eq!(analysis.known_count, 0);
    assert_eq!(analysis.new_count, 0);
}

#[tokio::test]
async fn analyze_text_only_symbols_returns_empty() {
    real_dictionaries_or_skip!();

    let user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let repo = InMemoryUserRepository::with_user(user);
    let use_case = AnalyzeTextForCardsUseCase::new(&repo);

    let analysis = use_case.execute("！？。、".to_string()).await.unwrap();

    assert!(analysis.words.is_empty());
    assert_eq!(analysis.total_found, 0);
}

#[tokio::test]
async fn analyze_text_marks_known_words() {
    real_dictionaries_or_skip!();

    let mut user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let card = create_test_vocab_card("猫");
    user.create_card(card).expect("Failed to create card");

    let repo = InMemoryUserRepository::with_user(user);
    let use_case = AnalyzeTextForCardsUseCase::new(&repo);

    let analysis = use_case
        .execute("私は猫が好きです。".to_string())
        .await
        .unwrap();

    let cat_word = analysis.words.iter().find(|w| w.base_form == "猫");
    assert!(cat_word.is_some());
    assert!(cat_word.unwrap().is_known);
    assert!(analysis.known_count >= 1);
}

#[tokio::test]
async fn analyze_text_counts_known_and_new() {
    real_dictionaries_or_skip!();

    let mut user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let card = create_test_vocab_card("猫");
    user.create_card(card).expect("Failed to create card");

    let repo = InMemoryUserRepository::with_user(user);
    let use_case = AnalyzeTextForCardsUseCase::new(&repo);

    let analysis = use_case
        .execute("私は猫が好きです。".to_string())
        .await
        .unwrap();

    assert_eq!(
        analysis.total_found,
        analysis.known_count + analysis.new_count
    );
    assert!(analysis.known_count >= 1);
    assert!(analysis.new_count >= 1);
}

#[tokio::test]
async fn analyze_text_deduplicates_words() {
    real_dictionaries_or_skip!();

    let user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let repo = InMemoryUserRepository::with_user(user);
    let use_case = AnalyzeTextForCardsUseCase::new(&repo);

    let analysis = use_case
        .execute("猫が猫を見た。猫は可愛い。".to_string())
        .await
        .unwrap();

    let cat_count = analysis
        .words
        .iter()
        .filter(|w| w.base_form == "猫")
        .count();
    assert_eq!(cat_count, 1, "Duplicate words should be deduplicated");
}

#[rstest]
#[case::control("たべる 食べる たべました", "食べる")]
#[case::kaku("かく 書く かいた", "書く")]
#[case::kiku("きく 聞く きいた", "聞く")]
#[case::matsu("まつ 待つ まった", "待つ")]
#[case::omou("おもう 思う おもった", "思う")]
#[case::utau("うたう 歌う うたった", "歌う")]
#[case::yomu("よむ 読む よんだ", "読む")]
#[case::aruku("あるく 歩く あるいた", "歩く")]
#[case::kaku_negative("かかない 書く かきました", "書く")]
#[case::yomu_te("よむ 読む よんで", "読む")]
#[case::kaeru_te("かえる 帰る かえって", "帰る")]
#[case::au_te("あう 会う あって", "会う")]
#[case::arau_te("あらう 洗う あらって", "洗う")]
#[case::shinu_te("しぬ 死ぬ しんで", "死ぬ")]
#[case::miru_tai("みる 見る みたい", "見る")]
#[case::kaku_negative_past("かく 書く かかなかった", "書く")]
#[case::yomu_polite_negative("よむ 読む よみません", "読む")]
#[case::shinu_tara("しぬ 死ぬ しんだら", "死ぬ")]
#[case::kaku_tara("かく 書く かいたら", "書く")]
#[case::fullwidth_space("かく\u{3000}書く\u{3000}かいた", "書く")]
#[case::hana("はな 花", "花")]
#[case::hayai("はやい 早い", "早い")]
#[case::nomu_te("のむ 飲む のんで", "飲む")]
#[case::toru_potential("とる 取る とれた", "取る")]
#[case::hairu_te("はいる 入る はいって", "入る")]
#[case::kau("かう 買う かった", "買う")]
#[case::tatsu("たつ 立つ たった", "立つ")]
#[case::utsu("うつ 打つ うった", "打つ")]
#[case::comma_ja("かく、書く、かいた", "書く")]
#[case::comma_ascii("かく, 書く, かいた", "書く")]
#[case::period("かく 書く かいた。", "書く")]
#[case::period_ascii("かく. 書く. かいた", "書く")]
#[case::trailing_period_ascii("かく 書く かいた.", "書く")]
#[case::quotes("「かく」 「書く」 「かいた」", "書く")]
#[case::corner_quotes("『はな』 『花』", "花")]
#[case::double_quotes("\"はな\" \"花\"", "花")]
#[case::single_quotes("'はな' '花'", "花")]
#[case::fullwidth_comma("はな，花", "花")]
#[case::fullwidth_period("はな．花", "花")]
#[case::hana_punct("はな、花", "花")]
#[case::hayai_punct("はやい、早い", "早い")]
#[case::nomu_punct("のむ、飲む、のんで", "飲む")]
#[case::shinu_tara_punct("しぬ、死ぬ、しんだら", "死ぬ")]
#[case::hairu_punct("はいる、入る、はいって", "入る")]
#[case::kaku_inflected_kanji("かく、書く、書きました", "書く")]
#[case::owner_taberu("たべる、食べる、たべました", "食べる")]
#[case::inherited_tai("見る、みたい", "見る")]
#[case::kaku_te("かく、書く、書いて", "書く")]
#[case::kaku_ba("かく、書く、書けば", "書く")]
#[case::omou_te("おもう、思う、思って", "思う")]
#[case::taberu_te("たべる、食べる、たべて", "食べる")]
#[tokio::test]
async fn analyze_text_collapses_godan_script_and_inflection_variants(
    #[case] input: &str,
    #[case] expected: &str,
) {
    real_dictionaries_or_skip!();

    // Arrange
    let user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let repo = InMemoryUserRepository::with_user(user);
    let use_case = AnalyzeTextForCardsUseCase::new(&repo);

    // Act — the same three writings the words drawer analyses in one pass.
    let analysis = use_case.execute(input.to_string()).await.unwrap();

    // Assert — one card candidate, and it must be the kanji lemma (uwuwu#1463 US-1).
    assert_eq!(analysis.words.len(), 1, "input: {input}");
    assert_eq!(analysis.total_found, 1, "input: {input}");
    assert_eq!(analysis.words[0].base_form, expected, "input: {input}");
}

#[tokio::test]
async fn analyze_text_keeps_independent_words_beside_a_writing_anchor() {
    real_dictionaries_or_skip!();

    // Arrange
    let user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let repo = InMemoryUserRepository::with_user(user);
    let use_case = AnalyzeTextForCardsUseCase::new(&repo);

    // Act — a sentence with a kanji anchor must keep every other article.
    let sentence = use_case
        .execute("本を読むのはほんとうに楽しいです。".to_string())
        .await
        .unwrap();
    let two_sentences = use_case
        .execute("あの子はことがすきです。これをください。".to_string())
        .await
        .unwrap();
    // Even in writing-list mode a longer word sharing the anchor's prefix is independent.
    let list = use_case.execute("本 ほんとう".to_string()).await.unwrap();

    // Assert — NFT-3: 本当, こと, これ survive next to their anchors.
    let bases: Vec<&str> = sentence
        .words
        .iter()
        .map(|w| w.base_form.as_str())
        .collect();
    assert!(bases.contains(&"本"), "{bases:?}");
    assert!(bases.contains(&"本当"), "{bases:?}");
    let bases: Vec<&str> = two_sentences
        .words
        .iter()
        .map(|w| w.base_form.as_str())
        .collect();
    assert!(bases.contains(&"こと"), "{bases:?}");
    assert!(bases.contains(&"此れ"), "{bases:?}"); // これ — самостоятельная статья
    let bases: Vec<&str> = list.words.iter().map(|w| w.base_form.as_str()).collect();
    assert!(bases.contains(&"本当"), "{bases:?}");

    // Предложения с внутренней пунктуацией не попадают в режим списка (H1/r8).
    for sentence in [
        "いえいえ。気をつけて行ってきて下さいね",
        "会う約束をした。お金があった。",
        "部屋に入る。かれはいる。",
    ] {
        let result = use_case.execute(sentence.to_string()).await.unwrap();
        assert!(
            result.words.len() >= 2,
            "sentence lost words: {sentence} → {:?}",
            result.words
        );
    }
    let result = use_case
        .execute("会う約束をした。お金があった。".to_string())
        .await
        .unwrap();
    let bases: Vec<&str> = result.words.iter().map(|w| w.base_form.as_str()).collect();
    assert!(
        bases.iter().any(|base| base.contains("有")),
        "有る must survive: {bases:?}"
    );

    // Морфема несовпадающего чтения (かい при опоре 書く) не пропадает (C2).
    let c2 = use_case
        .execute("書く 書いた かい".to_string())
        .await
        .unwrap();
    assert!(c2.words.len() >= 2, "{:?}", c2.words);
    assert!(
        c2.words.iter().any(|w| w.base_form == "かい"),
        "{:?}",
        c2.words
    );
}

#[tokio::test]
async fn punctuation_lists_keep_independent_words() {
    real_dictionaries_or_skip!();

    // Arrange
    let user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let repo = InMemoryUserRepository::with_user(user);
    let use_case = AnalyzeTextForCardsUseCase::new(&repo);

    // Act — none of these inputs is a list of writings of one word. The
    // minimums are the observed row counts with the real dictionaries; the
    // second 書く input also exposes the form filter in the rows themselves.
    let inputs: &[(&str, usize)] = &[
        ("かく、書いた、かしました", 3),
        ("書く、かいた、かしました", 3),
        ("花、鳥", 2),
        ("見る、見える", 2),
        ("はな・花", 2),
        ("かく、カク、かいた", 2),
        ("いえいえ。気をつけて行ってきて下さいね", 6),
        (
            "月が昇る前に戻らねば、上さまに示しがつきません。このままでは…",
            9,
        ),
        ("会う約束をした。お金があった。", 5),
    ];
    let results: Vec<Vec<String>> = futures::future::join_all(
        inputs
            .iter()
            .map(|(input, _)| use_case.execute(input.to_string())),
    )
    .await
    .into_iter()
    .map(|result| {
        result
            .unwrap()
            .words
            .into_iter()
            .map(|word| word.base_form)
            .collect()
    })
    .collect();

    // Assert — no article is swallowed, including the foreign-form article
    // that would disappear if the content filter were removed.
    for ((input, minimum), words) in inputs.iter().zip(results.iter()) {
        assert!(words.len() >= *minimum, "{input} → {words:?}");
    }
    let sentence = use_case
        .execute("会う約束をした。お金があった。".to_string())
        .await
        .unwrap();
    assert!(
        sentence
            .words
            .iter()
            .any(|word| word.base_form.contains("有")),
        "有る must survive: {:?}",
        sentence.words
    );
}

#[tokio::test]
async fn punctuation_list_without_explicit_lemma_does_not_collapse() {
    real_dictionaries_or_skip!();

    // Arrange
    let user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let repo = InMemoryUserRepository::with_user(user);
    let use_case = AnalyzeTextForCardsUseCase::new(&repo);

    // Act — all parts are forms of 書く, but its dictionary form is not typed.
    let analysis = use_case
        .execute("かく、書いた、かきました".to_string())
        .await
        .unwrap();

    // Assert — even with the gate open no anchor is available, so all three
    // articles stay in analysis (the gate flag itself is pinned in the
    // writing-list unit tests).
    assert_eq!(analysis.words.len(), 3, "{:?}", analysis.words);
}

#[tokio::test]
async fn two_lemma_writing_list_with_overlapping_forms_keeps_both_articles() {
    real_dictionaries_or_skip!();

    // Arrange — かける is both a form of 書く and the reading of 掛ける.
    let user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let repo = InMemoryUserRepository::with_user(user);
    let use_case = AnalyzeTextForCardsUseCase::new(&repo);

    // Act — a second kanji lemma must disqualify the list even when every
    // part happens to match the first lemma's form table.
    let analysis = use_case
        .execute("書く、かく、掛ける".to_string())
        .await
        .unwrap();
    let words: Vec<&str> = analysis
        .words
        .iter()
        .map(|word| word.base_form.as_str())
        .collect();

    // Assert — both articles and the unanchored hiragana article survive.
    assert_eq!(words.len(), 3, "{words:?}");
    assert!(words.contains(&"書く"), "{words:?}");
    assert!(words.contains(&"掛ける"), "{words:?}");
}

#[tokio::test]
async fn analyze_text_without_user_returns_error() {
    real_dictionaries_or_skip!();

    let repo = InMemoryUserRepository::new();
    let use_case = AnalyzeTextForCardsUseCase::new(&repo);

    let result = use_case.execute("テスト".to_string()).await;

    assert!(matches!(result, Err(OrigaError::CurrentUserNotExist)));
}

#[tokio::test]
async fn analyze_text_provides_word_details() {
    real_dictionaries_or_skip!();

    let user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let repo = InMemoryUserRepository::with_user(user);
    let use_case = AnalyzeTextForCardsUseCase::new(&repo);

    let analysis = use_case
        .execute("私は猫が好きです。".to_string())
        .await
        .unwrap();

    for word in &analysis.words {
        assert!(!word.base_form.is_empty());
        assert!(!word.reading.is_empty());
    }
}

#[tokio::test]
async fn analyze_text_mixed_japanese_and_latin() {
    real_dictionaries_or_skip!();

    let user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let repo = InMemoryUserRepository::with_user(user);
    let use_case = AnalyzeTextForCardsUseCase::new(&repo);

    let analysis = use_case
        .execute("Hello世界Goodbye".to_string())
        .await
        .unwrap();

    let has_world = analysis.words.iter().any(|w| w.base_form.contains("世界"));
    assert!(has_world, "Should find Japanese words in mixed text");
}

#[tokio::test]
async fn analyze_text_long_text() {
    real_dictionaries_or_skip!();

    let user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let repo = InMemoryUserRepository::with_user(user);
    let use_case = AnalyzeTextForCardsUseCase::new(&repo);

    let long_text = "私は昨日、東京に行きました。東京はとても大きい都市です。\
                     電車で新宿まで行って、友達と会いました。\
                     一緒に寿司を食べました。とても美味しかったです。";

    let analysis = use_case.execute(long_text.to_string()).await.unwrap();

    assert!(analysis.total_found > 5, "Long text should have many words");
    assert_eq!(analysis.words.len(), analysis.total_found);
}

#[tokio::test]
async fn analyze_text_whitespace_only() {
    real_dictionaries_or_skip!();

    let user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let repo = InMemoryUserRepository::with_user(user);
    let use_case = AnalyzeTextForCardsUseCase::new(&repo);

    let analysis = use_case.execute("   \t\n  ".to_string()).await.unwrap();

    assert!(analysis.words.is_empty());
}
