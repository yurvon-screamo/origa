/**
 * The autosave indicator in its SAVED state, in every UI locale.
 *
 * The step that changes a profile field waits for this pattern before it
 * continues: the field must be durable before the next page reads it. The
 * SAVING state must not match. It used to: after the interface switched to
 * English the indicator read "Saving...", the wait returned, and the home
 * page rendered its sidebar in the previous locale (E2E core on the master
 * run 50984408658, i18n_en, «боковая навигация на английском»).
 *
 * Strings of `profile.autosave_saved` in origa_ui/locales/*.json.
 */
export const AUTOSAVE_SAVED_RE = /saved|сохранено|đã lưu|저장됨/i;
