//! Part of `markdown.rs`, extracted without behavior change (uwuwu#3493).

use super::*;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_b::*;
#[allow(unused_imports)]
mod part_b;


#[component]
pub fn MarkdownText(
    #[prop(into)] content: Signal<String>,
    known_kanji: HashSet<char>,
    #[prop(optional, into)] variant: Signal<MarkdownVariant>,
    #[prop(optional, into)] class: Signal<String>,
    #[prop(optional, default = true)] furigana: bool,
    #[prop(optional, default = false)] glue_punctuation: bool,
    #[prop(optional, into)] test_id: Signal<String>,
) -> impl IntoView {
    let auth: Option<AuthStore> = use_context::<AuthStore>();
    let html_content = Memo::new(move |_| {
        let rendered = render_markdown(&content.get());
        let rendered = if furigana {
            // Both furigana sources install after the page may have mounted
            // (the tokenizer warms in the background, the grammar precompute
            // view is spawned): read their readiness so the block re-renders
            // when either arrives (uwuwu#3016).
            if let Some(store) = auth.clone() {
                let _ = store.is_dictionary_loaded.get();
                let _ = store.is_grammar_precompute_installed.get();
            }
            add_furigana_to_html(&rendered, &known_kanji)
        } else {
            rendered
        };
        if glue_punctuation {
            glue_trailing_punctuation(&rendered)
        } else {
            rendered
        }
    });

    let test_id_val = move || {
        let val = test_id.get();
        if val.is_empty() { None } else { Some(val) }
    };

    view! {
        <div
            class=move || {
                let variant_class = match variant.get() {
                    MarkdownVariant::Default => "prose prose-sm",
                    MarkdownVariant::Compact => "prose prose-xs",
                    MarkdownVariant::Large => "prose prose-lg",
                };
                format!("markdown-text {} {}", variant_class, class.get())
            }
            data-testid=test_id_val
        >
            <div inner_html=move || html_content.get() />
        </div>
    }
}
