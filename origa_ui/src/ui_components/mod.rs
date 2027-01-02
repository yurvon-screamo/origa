mod alert;
mod audio_buttons;
mod audio_player;
mod avatar;
mod boot_splash;
mod bottom_nav;
mod button;
mod card;
mod card_action_bar;
mod chart_scale;
mod checkbox;
mod collapsible;
mod confirm_modal;
mod connectivity_banner;
mod delete_button;
mod delete_confirm_modal;
mod disclosure_chevron;
mod divider;
mod drawer;
mod dropdown;
mod error_alert;
mod example_ruby_text;
mod favorite_button;
mod feedback_modal;
mod font_face;
mod furigana;
pub(crate) mod furigana_hover;
mod input;
pub(crate) mod kanji_animation;
pub(crate) mod kanji_tile;
mod language_toggle;
mod layout;
mod legal_links;
mod level_selector;
mod loading;
mod logo;
mod markdown;
mod markdown_examples;
mod modal;
mod multi_line_chart;
mod nav_config;
mod ocr_loading_stage;
mod offline_bundle_card;
mod page_header;
mod progress;
mod reading_group;
mod recovery_banner;
mod search;
mod selected_count;
mod sidebar;
mod skeleton;

#[cfg(all(target_arch = "wasm32", test))]
pub(crate) mod component_i18n_wasm_tests;
#[cfg(all(target_arch = "wasm32", test))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod component_wasm_tests;
#[cfg(all(target_arch = "wasm32", test))]
mod content_wasm_tests;
#[cfg(all(target_arch = "wasm32", test))]
mod context_wasm_tests;
#[cfg(all(target_arch = "wasm32", test))]
mod example_ruby_text_wasm_tests;
#[cfg(all(target_arch = "wasm32", test))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod feedback_modal_wasm_tests;
mod feedback_wasm_tests;
mod filter_tag;
#[cfg(all(target_arch = "wasm32", test))]
mod form_wasm_tests;
#[cfg(all(target_arch = "wasm32", test))]
mod kanji_animation_wasm_tests;
#[cfg(all(target_arch = "wasm32", test))]
#[cfg(all(target_arch = "wasm32", test))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod layout_wasm_tests;
#[cfg(all(target_arch = "wasm32", test))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod overlay_wasm_tests;
#[cfg(all(target_arch = "wasm32", test))]
mod router_wasm_tests;

// Test-only re-exports (kept with the test module declarations).
#[cfg(all(target_arch = "wasm32", test))]
pub(crate) use toast::Toast;
mod stepper;
mod tabs;
mod tag;
mod test_id;
mod text_to_speech;
#[cfg(test)]
mod text_to_speech_wasm_tests;
mod toast;
mod tooltip;
mod translator;
mod typography;
mod update_drawer;
mod word_audio;
#[cfg(test)]
mod word_audio_wasm_tests;
mod word_translations;

pub use alert::{Alert, AlertType};
pub use audio_buttons::AudioButtons;
pub use audio_player::AudioPlayer;
pub use avatar::Avatar;
#[cfg(all(target_arch = "wasm32", test))]
pub use avatar::AvatarSize;
pub use boot_splash::hide_boot_splash;
pub use bottom_nav::{BottomTabBar, bottom_nav_visible_for, is_nav_hidden_path};
pub use button::{Button, ButtonSize, ButtonVariant};
pub use card::Card;
pub use card_action_bar::CardActionBar;
pub use checkbox::Checkbox;
pub use collapsible::CollapsibleDescription;
pub use confirm_modal::ConfirmModal;
pub use connectivity_banner::ConnectivityBanner;
pub use delete_button::DeleteButton;
pub use delete_confirm_modal::DeleteConfirmModal;
pub use disclosure_chevron::DisclosureChevron;
pub use divider::{Divider, DividerVariant};
pub use drawer::Drawer;
pub use dropdown::{Dropdown, DropdownItem};
pub use error_alert::ErrorAlert;
pub use example_ruby_text::{ExampleRubyText, HighlightRange};
pub use favorite_button::FavoriteButton;
pub use feedback_modal::FeedbackModal;
pub use font_face::inject_font_faces;
pub use furigana::FuriganaText;
pub use input::Input;
pub use kanji_animation::{KanjiAnimation, KanjiViewMode, KanjiWritingSection};
pub use kanji_tile::{KanjiStrokePaths, KanjiTileGlyph};
pub use language_toggle::NativeLanguageToggle;
pub use layout::{CardLayout, CardLayoutSize, PageLayout, PageLayoutVariant};
pub use legal_links::legal_links;
pub use level_selector::LevelSelector;
pub use loading::{LoadingOverlay, Spinner};
pub use logo::{Logo, LogoSize};
pub use markdown::{MarkdownText, MarkdownVariant};
pub mod markdown_glue;
pub use markdown_examples::{example_fences_to_paragraphs, strip_emphasis_markers};
pub use modal::Modal;
mod modal_visual_viewport;
pub use multi_line_chart::{ChartLine, MultiLineChart};
pub use nav_config::NavRoute;
pub use ocr_loading_stage::{
    LoadingStageItem, OcrLoadingStage, OcrLoadingState, OcrPhase, ProgressInfo, StageType,
    get_stage_info, stage_phase,
};
pub use offline_bundle_card::OfflineBundleCard;
pub use page_header::PageHeader;
pub use progress::ProgressBar;
pub use reading_group::{ReadingGroup, ReadingItem};
pub use recovery_banner::RecoveryBanner;
pub use search::Search;
pub use selected_count::SelectedCount;
pub use sidebar::Sidebar;
pub use skeleton::Skeleton;
pub use translator::TranslatorText;

pub use filter_tag::FilterTag;
pub use stepper::{Stepper, StepperStep};
pub use tabs::{TabItem, Tabs};
pub use tag::{Tag, TagVariant};
pub use test_id::derive_test_id;
pub use text_to_speech::{
    extract_japanese_text, get_reading_from_text, is_speech_supported, speak_tts_text,
    speak_tts_text_with_callback, stop_speech,
};
pub use toast::{ToastContainer, ToastData, ToastType};
pub use tooltip::{Tooltip, TooltipPlacementMode};
pub use typography::{DisplayText, Heading, HeadingLevel, Text, TextSize, TypographyVariant};
pub use update_drawer::UpdateDrawer;
pub use word_audio::{
    audio_generation_is_current, current_audio_generation, register_audio, speak_word,
    speak_word_with_callback, stop_current_audio, word_audio_available,
};
pub use word_translations::WordTranslations;
