use crate::core::file_picker::PickerKind;
use crate::i18n::{format_card_count_acc, t, use_i18n};
use crate::pages::words::native_file_button::NativeFilePickerButton;
use crate::repository::HybridUserRepository;
use crate::ui_components::{
    Alert, AlertType, Button, ButtonVariant, Dropdown, DropdownItem, Spinner, Text, TextSize,
    TypographyVariant,
};
use crate::utils::file::read_file_as_bytes;
use crate::utils::use_drag_and_drop;
use leptos::prelude::*;
use leptos::task::spawn_local;
use origa::use_cases::{
    AnkiCard, AnkiFieldInfo, ImportAnkiPackUseCase, extract_anki_db_bytes, extract_cards,
    read_anki_database,
};
use std::sync::Arc;
use tracing::error;
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_a::*;
#[allow(unused_imports)]
mod part_a;


#[derive(Clone, Copy, PartialEq, Default, Debug)]
enum Stage {
    #[default]
    Idle,
    Loading,
    FieldSelect,
    Preview,
    Importing,
    Done,
    Error,
}

