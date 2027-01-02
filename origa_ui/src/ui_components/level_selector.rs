use crate::i18n::{td_string, use_i18n};
use crate::ui_components::{Button, ButtonVariant, Text, TextSize, TypographyVariant};
use leptos::prelude::*;
use origa::domain::{JapaneseLevel, Step};

/// Один уровень оси выбора: подпись кнопки, ключ теста и стабильный ключ
/// списка. Оси две: JLPT (чужая разметка, цель экзамена) и ступени Origa
/// (uwuwu#3164).
pub trait LevelLabel: Copy + PartialEq + Send + Sync + 'static {
    fn label(&self) -> String;
    fn test_id(&self) -> String;
}

impl LevelLabel for JapaneseLevel {
    fn label(&self) -> String {
        format!("{self:?}")
    }

    fn test_id(&self) -> String {
        format!("{:?}", self).to_lowercase()
    }
}

impl LevelLabel for Step {
    fn label(&self) -> String {
        self.to_string()
    }

    fn test_id(&self) -> String {
        self.to_string().to_lowercase()
    }
}

/// Row of level buttons over one axis (`L: LevelLabel`). The title names
/// the axis: «JLPT» by default, the step axis passes its own.
#[component]
pub fn LevelSelector<L: LevelLabel>(
    levels: Vec<L>,
    selected_level: RwSignal<L>,
    on_select: Callback<L>,
    #[prop(optional, into)] test_id_prefix: Signal<String>,
    #[prop(optional, into)] title: Option<Signal<String>>,
) -> impl IntoView {
    let i18n = use_i18n();
    let title = title.unwrap_or_else(|| {
        Signal::derive(move || td_string!(i18n.get_locale(), ui.level_jlpt).to_string())
    });
    view! {
        <div>
            <Text size=TextSize::Small variant=TypographyVariant::Muted class=Signal::derive(|| "mb-2".to_string())>
                {title}
            </Text>
            <div class="flex flex-wrap gap-2">
                <For
                    each=move || levels.clone()
                    key=|level| format!("{:?}", level.test_id())
                    children=move |level| {
                        let level_for_btn = level;
                        let is_selected = move || selected_level.get() == level_for_btn;
                        let btn_test_id = Signal::derive(move || {
                            let prefix = test_id_prefix.get();
                            if prefix.is_empty() {
                                String::new()
                            } else {
                                format!("{}-{}", prefix, level_for_btn.test_id())
                            }
                        });
                        view! {
                            <Button
                                variant=move || if is_selected() { ButtonVariant::Olive } else { ButtonVariant::Default }
                                on_click={let on_select = on_select; Callback::new(move |_| on_select.run(level_for_btn))}
                                test_id=btn_test_id
                            >
                                {level_for_btn.label()}
                            </Button>
                        }
                    }
                />
            </div>
        </div>
    }
}
