"""Part of train_d1.py, extracted without behavior change (uwuwu#3493)."""

import json

LANG_NAME = {
    "ru": "Russian",
    "en": "English",
    "vi": "Vietnamese",
    "ko": "Korean",
    "zh-Hans": "Chinese (Simplified)",
    "zh-Hant-TW": "Traditional Chinese (Taiwan)",
}


def state_of(state, translation, lang):
    return json.dumps(
        {
            "japanese": state,
            "translation": translation,
            "target_locale": f"{lang} ({LANG_NAME.get(lang, lang)})",
        },
        ensure_ascii=False,
    )
