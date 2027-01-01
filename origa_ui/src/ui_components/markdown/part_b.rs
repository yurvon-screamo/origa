//! Part of `markdown.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub(crate) fn add_furigana_to_html(html: &str, known_kanji: &HashSet<char>) -> String {
    let document = Html::parse_document(html);
    let mut result = String::new();

    fn process_node(
        node_ref: NodeRef<'_, Node>,
        output: &mut String,
        in_skip: bool,
        known_kanji: &HashSet<char>,
    ) {
        match node_ref.value() {
            Node::Text(text) => {
                write_text_node(text, in_skip, known_kanji, output);
            },
            Node::Element(elem) => {
                let tag = elem.name();
                let should_skip = in_skip || SKIP_TAGS.contains(&tag);

                write_element_start(elem, output);
                if is_void_element(tag) {
                    // Void elements have no children and no closing tag.
                    return;
                }

                for child in node_ref.children() {
                    process_node(child, output, should_skip, known_kanji);
                }

                output.push_str(&format!("</{}>", tag));
            },
            _ => {
                for child in node_ref.children() {
                    process_node(child, output, in_skip, known_kanji);
                }
            },
        }
    }

    for node_ref in document.tree.root().children() {
        process_node(node_ref, &mut result, false, known_kanji);
    }

    result
}
