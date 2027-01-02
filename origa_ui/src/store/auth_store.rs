use leptos::prelude::*;
use leptos::task::spawn_local;
use origa::domain::{OrigaError, User};
use origa::traits::UserRepository;

use crate::i18n::{I18nContext, Locale};
use crate::pages::login::auth_handlers::get_or_create_profile;

use crate::repository::{
    AuthError, HybridUserRepository, LoginFailure, OAuthFailure, TrailBaseClient,
    classify_login_failure, clear_session_async, get_session_async, set_session_async,
    trailbase_session::{is_refresh_in_progress, should_refresh_session},
};

/// Installs the loaded user's card-token precompute (#521): word and
/// lesson renders then answer from the store instead of the tokenizer
/// dictionary. Cards without a persisted cache are skipped — their
/// renders use the live tokenization fallback (#524).
fn install_user_card_precompute(user: &User) {
    let vocabulary_cards: Vec<&origa::domain::VocabularyCard> = user
        .knowledge_set()
        .study_cards()
        .values()
        .filter_map(|study_card| match study_card.card() {
            origa::domain::Card::Vocabulary(card) => Some(card),
            _ => None,
        })
        .collect();
    if !vocabulary_cards.is_empty() {
        origa::domain::install_precompute_for_cards(vocabulary_cards);
    }
}

/// AuthStore - centralized authentication state management
/// Single source of truth for:
/// - Current user (None = not authenticated)
/// - Loading states
/// - Auth actions (login, logout, delete)
#[derive(Clone)]
pub struct AuthStore {
    client: TrailBaseClient,
    repository: HybridUserRepository,

    /// Current authenticated user (None = not logged in)
    pub user: RwSignal<Option<User>>,

    /// App is checking session on startup
    pub is_checking_session: RwSignal<bool>,

    /// OAuth flow in progress
    pub is_oauth_loading: RwSignal<bool>,

    /// Last OAuth error message (shown on login page)
    pub oauth_error: RwSignal<Option<String>>,

    /// The cross-origin backend bridge (task origa#3581) could not run
    /// (backend unreachable at preflight): the login page shows the
    /// failure alert with a retry; the stashed `next` is restored.
    pub bridge_failed: RwSignal<bool>,

    /// Sync operation in progress
    pub is_syncing: RwSignal<bool>,

    // --- Granular data loading signals ---
    pub is_vocabulary_loaded: RwSignal<bool>,
    pub is_kanji_loaded: RwSignal<bool>,
    pub is_grammar_loaded: RwSignal<bool>,
    pub is_kanji_components_loaded: RwSignal<bool>,
    /// Счётные суффиксы (issue #415): не критический ресурс — при сбое
    /// загрузки приложение работает без counter-карт (деградация).
    pub is_counters_loaded: RwSignal<bool>,
    pub is_phrases_loaded: RwSignal<bool>,
    pub is_pitch_audio_loaded: RwSignal<bool>,
    /// Dictionary tokenizer (SudachiDict) loaded
    pub is_dictionary_loaded: RwSignal<bool>,
    /// The grammar precompute view is installed (a markdown block mounted
    /// before it re-renders on this flag, uwuwu#3016).
    pub is_grammar_precompute_installed: RwSignal<bool>,
    pub is_furigana_loaded: RwSignal<bool>,
    pub is_jlpt_content_loaded: RwSignal<bool>,

    /// Guard against triggering start_dictionary_loading multiple times
    pub is_data_loading_started: RwSignal<bool>,

    /// Full critical failure of the last startup pipeline run (ADR-053):
    /// every critical resource failed and there is no cached fallback.
    /// Renders the load-error screen; cleared by Retry.
    pub load_failure: RwSignal<bool>,

    /// Startup run counter: Retry bumps it, and only the current
    /// generation may set completion/failure signals — a stale run's
    /// late error must not override a retry in flight.
    pub load_generation: RwSignal<u64>,

    /// Partial startup failure (uwuwu#3080): at least one critical
    /// dictionary is missing and the deferred recovery is scheduled or
    /// exhausted. Shows the recovery banner; cleared by a run that loads
    /// everything.
    pub recovery_pending: RwSignal<bool>,

    /// Logout in progress (prevents race conditions)
    is_logging_out: RwSignal<bool>,

    /// Delete account in progress
    is_deleting_account: RwSignal<bool>,
}

impl AuthStore {
    /// Create new AuthStore with default dependencies
    pub fn new() -> Self {
        Self {
            client: TrailBaseClient::new(),
            repository: HybridUserRepository::new(),
            user: RwSignal::new(None),
            is_checking_session: RwSignal::new(true),
            is_oauth_loading: RwSignal::new(false),
            oauth_error: RwSignal::new(None),
            bridge_failed: RwSignal::new(false),
            is_syncing: RwSignal::new(false),
            is_vocabulary_loaded: RwSignal::new(false),
            is_kanji_loaded: RwSignal::new(false),
            is_grammar_loaded: RwSignal::new(false),
            is_kanji_components_loaded: RwSignal::new(false),
            is_counters_loaded: RwSignal::new(false),
            is_phrases_loaded: RwSignal::new(false),
            is_pitch_audio_loaded: RwSignal::new(false),
            is_dictionary_loaded: RwSignal::new(false),
            is_grammar_precompute_installed: RwSignal::new(false),
            is_furigana_loaded: RwSignal::new(false),
            is_jlpt_content_loaded: RwSignal::new(false),
            is_data_loading_started: RwSignal::new(false),
            load_failure: RwSignal::new(false),
            load_generation: RwSignal::new(0),
            recovery_pending: RwSignal::new(false),
            is_logging_out: RwSignal::new(false),
            is_deleting_account: RwSignal::new(false),
        }
    }

    // ========================================
    // Computed / Derived State
    // ========================================

    /// Returns a reactive Memo indicating if user is authenticated
    /// Use this in views: <Show when=move || auth_store.is_authenticated().get()>
    pub fn is_authenticated(&self) -> Memo<bool> {
        let user = self.user;
        Memo::new(move |_| user.with(|u| u.is_some()))
    }

    /// Returns a reactive Memo indicating if ALL overlay-gating data
    /// resources are loaded. The tokenizer dictionary is intentionally
    /// NOT among them (#521): renders answer from the precompute store
    /// and it warms up in the background.
    pub fn is_all_data_loaded(&self) -> Memo<bool> {
        let v = self.is_vocabulary_loaded;
        let k = self.is_kanji_loaded;
        let g = self.is_grammar_loaded;
        let r = self.is_kanji_components_loaded;
        let p = self.is_phrases_loaded;
        let pa = self.is_pitch_audio_loaded;
        let f = self.is_furigana_loaded;
        let j = self.is_jlpt_content_loaded;
        Memo::new(move |_| {
            v.get() && k.get() && g.get() && r.get() && p.get() && pa.get() && f.get() && j.get()
        })
    }

    /// Get repository for use cases
    pub fn repository(&self) -> &HybridUserRepository {
        &self.repository
    }

    /// Get TrailBase client for auth operations
    pub fn client(&self) -> &TrailBaseClient {
        &self.client
    }

    /// Load user after successful authentication.
    ///
    /// When neither the local store nor the server holds a user record for
    /// the signed-in session, the profile is bootstrapped through the same
    /// `get_or_create_profile` a fresh login uses (owner decision in
    /// #1449, 21.11.2026): a valid session must not strand the user on the
    /// login form. The #492 guard inside the bootstrap refuses to mint
    /// while a live remote record exists, so the canonical row is never
    /// shadowed by an empty profile.
    async fn load_user_after_auth(
        &self,
        i18n: &I18nContext<Locale>,
        user_signal: RwSignal<Option<User>>,
    ) -> Result<(), OrigaError> {
        match self.repository.get_current_user().await {
            Ok(Some(user)) => {
                install_user_card_precompute(&user);
                user_signal.set(Some(user));
                Ok(())
            },
            Ok(None) => {
                // The merge inside the bootstrap seeds the local store from
                // the remote row when one exists; when even that yields
                // nothing, the bootstrap mints a fresh profile from the
                // session and pushes the canonical record to the server.
                // An OAuth callback can persist a session with an empty
                // email (the product treats it as an error via
                // `email_not_in_token`); minting from such a session would
                // push a canonical record with empty email/username — the
                // same guard the sibling call sites carry.
                let email = match get_session_async().await {
                    Some(session) if !session.email.is_empty() => session.email,
                    Some(_) => {
                        tracing::warn!(
                            "Boot profile bootstrap skipped: session has an empty email"
                        );
                        return Ok(());
                    },
                    None => return Ok(()),
                };
                match get_or_create_profile(self, &email, i18n).await {
                    Ok(user) => {
                        install_user_card_precompute(&user);
                        user_signal.set(Some(user));
                    },
                    Err(e) => {
                        tracing::error!("Boot profile bootstrap failed: {e}");
                    },
                }
                Ok(())
            },
            Err(e) => {
                tracing::error!("Failed to load user: {:?}", e);
                Err(e)
            },
        }
    }

    // ========================================
    // Initialization
    // ========================================

    /// Check existing session from LocalStorage on app start.
    /// Offline-first: loads user from IndexedDB immediately, validates session in background.
    /// The `i18n` context seeds the native language of a bootstrapped profile
    /// (see [`Self::load_user_after_auth`]) the same way the login screen does.
    pub fn check_session(&self, i18n: &I18nContext<Locale>) {
        let user_signal = self.user;
        let is_checking = self.is_checking_session;

        if is_refresh_in_progress() {
            tracing::debug!("Refresh already in progress, skipping check_session");
            is_checking.set(false);
            return;
        }

        let client = self.client.clone();
        let repository = self.repository.clone();
        let store = self.clone();
        // I18nContext is Copy: a plain copy moves no state and keeps the
        // caller's context usable.
        let i18n = *i18n;

        spawn_local(async move {
            let session = match get_session_async().await {
                Some(s) => s,
                None => {
                    is_checking.set(false);
                    return;
                },
            };

            let local_user = repository.get_current_user().await;

            match local_user {
                Ok(Some(user)) => {
                    if session.email != user.email() {
                        tracing::warn!(
                            "Session email ({}) does not match local user email ({}), fetching from server",
                            session.email,
                            user.email()
                        );
                        let _ = store.load_user_after_auth(&i18n, user_signal).await;
                        is_checking.set(false);
                        return;
                    }
                    tracing::debug!("Loaded user from local storage: {}", user.id());
                    install_user_card_precompute(&user);
                    user_signal.set(Some(user));
                    is_checking.set(false);

                    if should_refresh_session(session.expires_at) {
                        let client_bg = client.clone();
                        let user_signal_bg = user_signal;
                        let is_checking_bg = is_checking;
                        spawn_local(async move {
                            if session.refresh_token.is_empty() {
                                tracing::warn!(
                                    "Session needs refresh but no refresh_token available"
                                );
                                return;
                            }

                            tracing::debug!("Background session refresh started");

                            // Gated: a request-path refresh may already be
                            // in flight (this direct call previously raced
                            // it into the refresh-token rotation 401).
                            match client_bg.refresh_session_gated().await {
                                Ok(new_session) => {
                                    tracing::info!("Background session refresh succeeded");
                                    if let Err(e) = set_session_async(&new_session).await {
                                        tracing::error!(
                                            "Failed to save refreshed session: {:?}",
                                            e
                                        );
                                    }
                                    let _ = store.load_user_after_auth(&i18n, user_signal_bg).await;
                                },
                                Err(AuthError::SessionExpired) => {
                                    tracing::warn!("Session definitively expired, logging out");
                                    clear_session_async().await;
                                    user_signal_bg.set(None);
                                    is_checking_bg.set(false);
                                },
                                Err(e) => {
                                    tracing::warn!(
                                        "Background session refresh failed (will retry later): {:?}",
                                        e
                                    );
                                },
                            }
                        });
                    }
                },
                Ok(None) => {
                    tracing::debug!("No local user found, fetching from server");
                    let _ = store.load_user_after_auth(&i18n, user_signal).await;
                    is_checking.set(false);
                },
                Err(e) => {
                    tracing::error!("Failed to read local user: {:?}", e);
                    let _ = store.load_user_after_auth(&i18n, user_signal).await;
                    is_checking.set(false);
                },
            }
        });
    }

    // ========================================
    // Auth Actions (Atomic)
    // ========================================

    /// Login with email/password
    pub async fn login(
        &self,
        email: &str,
        password: &str,
        i18n: &I18nContext<Locale>,
    ) -> Result<(), LoginFailure> {
        self.is_syncing.set(true);

        let result = self.client.login_with_email_password(email, password).await;

        match result {
            Ok(_) => {
                let session = get_session_async().await.ok_or_else(|| {
                    tracing::error!("Session not found after successful login");
                    LoginFailure::Network
                })?;

                match get_or_create_profile(self, &session.email, i18n).await {
                    Ok(user) => {
                        crate::store::lesson_handoff::clear_handoff();
                        install_user_card_precompute(&user);
                        self.user.set(Some(user));
                        self.is_syncing.set(false);
                        Ok(())
                    },
                    Err(e) => {
                        tracing::error!(
                            error = %e,
                            "Profile load failed after successful login"
                        );
                        self.is_syncing.set(false);
                        Err(LoginFailure::ProfileSync)
                    },
                }
            },
            Err(e) => {
                self.is_syncing.set(false);
                // Distinguish transport failures (nothing reached the server:
                // network down, DNS, CORS — Sentry-worthy incidents) from
                // server-answered auth rejections (wrong credentials — an
                // expected user-input path, not an incident). The transport
                // layer already logs raw network failures per-request; this
                // classification keeps login-specific context.
                match &e {
                    AuthError::NetworkError(_) | AuthError::ServerError(_) => {
                        tracing::error!(error = %e, "Login network failure");
                    },
                    _ => {
                        tracing::info!(error = %e, "Login rejected by server");
                    },
                }
                Err(classify_login_failure(&e))
            },
        }
    }

    /// Set session after OAuth callback
    pub async fn set_oauth_session(
        &self,
        code: &str,
        pkce_verifier: &str,
        i18n: &I18nContext<Locale>,
    ) -> Result<(), OAuthFailure> {
        if self.user.with(|u| u.is_some()) {
            self.is_oauth_loading.set(false);
            return Ok(());
        }

        self.is_oauth_loading.set(true);

        match self
            .client
            .exchange_auth_code_for_session(code, pkce_verifier)
            .await
        {
            Ok(session) => {
                if session.email.is_empty() {
                    self.is_oauth_loading.set(false);
                    return Err(OAuthFailure::Message(
                        i18n.get_keys_untracked()
                            .login()
                            .email_not_in_token()
                            .inner()
                            .to_string(),
                    ));
                }

                match get_or_create_profile(self, &session.email, i18n).await {
                    Ok(user) => {
                        crate::store::lesson_handoff::clear_handoff();
                        install_user_card_precompute(&user);
                        self.user.set(Some(user));
                        self.is_oauth_loading.set(false);
                        Ok(())
                    },
                    // The profile bootstrap error is already a localized,
                    // user-facing message produced by get_or_create_profile.
                    Err(e) => {
                        self.is_oauth_loading.set(false);
                        Err(OAuthFailure::Message(e))
                    },
                }
            },
            Err(e) => {
                self.is_oauth_loading.set(false);
                match &e {
                    AuthError::NetworkError(_) | AuthError::ServerError(_) => {
                        tracing::error!(error = %e, "OAuth token exchange failure");
                        Err(OAuthFailure::Network)
                    },
                    _ => {
                        tracing::error!(error = %e, "OAuth token exchange failed");
                        Err(OAuthFailure::Exchange)
                    },
                }
            },
        }
    }

    /// Logout - atomically clears all auth state
    pub async fn logout(&self) -> Result<(), OrigaError> {
        if self.is_logging_out.get() {
            return Ok(());
        }

        self.is_logging_out.set(true);

        let _ = self.client.logout().await;

        crate::repository::backend_api::clear_external_next();
        self.bridge_failed.set(false);

        self.clear_auth_state().await;

        self.is_logging_out.set(false);
        Ok(())
    }

    /// Delete account - atomically removes account and all local data
    pub async fn delete_account(&self) -> Result<(), OrigaError> {
        if self.is_deleting_account.get() {
            return Ok(());
        }

        self.is_deleting_account.set(true);

        // Capture user id before clearing auth state — we need it for the
        // local data cleanup after the remote record is gone. If there is no
        // loaded user, the account is in an anomalous state (authenticated
        // session but no domain User) — abort before touching the server.
        let user_id = self.user.with(|u| u.clone().map(|user| user.id()));

        if let Err(e) = self.repository.delete_remote(user_id).await {
            tracing::error!("Server account delete failed: {:?}", e);
            self.clear_auth_state().await;
            self.is_deleting_account.set(false);
            return Err(OrigaError::AccountDeletionFailed {
                reason: e.to_string(),
            });
        }

        // Invalidate the auth session on the server side. Best-effort — the
        // record is already deleted, so a lingering session token is harmless.
        let _ = self.client.logout().await;

        self.clear_auth_state().await;

        if let Some(id) = user_id
            && let Err(e) = self.repository.delete(id).await
        {
            tracing::error!(
                "Local user data delete failed after successful server deletion: {:?}",
                e
            );
        }

        self.is_deleting_account.set(false);
        Ok(())
    }

    fn reset_data_loading_signals(&self) {
        self.is_vocabulary_loaded.set(false);
        self.is_kanji_loaded.set(false);
        self.is_grammar_loaded.set(false);
        self.is_kanji_components_loaded.set(false);
        self.is_phrases_loaded.set(false);
        self.is_pitch_audio_loaded.set(false);
        self.is_dictionary_loaded.set(false);
        self.is_grammar_precompute_installed.set(false);
        self.is_furigana_loaded.set(false);
        self.is_jlpt_content_loaded.set(false);
        self.is_data_loading_started.set(false);
        // A stale failure verdict must not outlive its run: without this
        // reset, a logout after an offline failure would re-render the
        // error screen over a freshly (and successfully) loaded app.
        self.load_failure.set(false);
        self.recovery_pending.set(false);
        self.load_generation.update(|generation| *generation += 1);
    }

    /// Internal: Clear all authentication-related state
    async fn clear_auth_state(&self) {
        clear_session_async().await;
        // The lesson-exit stats handoff must never cross accounts.
        crate::store::lesson_handoff::clear_handoff();

        if let Some(user) = self.user.get() {
            let _ = self.repository.delete(user.id()).await;
        }

        self.user.set(None);
        origa::domain::reset_precomputed_store();
        crate::loaders::phrase_data_loader::reset_phrase_precompute_chunks();
        crate::loaders::dictionary::reset_tokenizer_lifecycle();
        self.reset_data_loading_signals();
    }

    // ========================================
    // Data Sync
    // ========================================

    /// Refresh user data from local storage
    pub async fn refresh_user(&self) -> Result<(), OrigaError> {
        match self.repository.get_current_user().await {
            Ok(Some(user)) => {
                install_user_card_precompute(&user);
                self.user.set(Some(user));
                Ok(())
            },
            Ok(None) => Err(OrigaError::CurrentUserNotExist),
            Err(e) => Err(e),
        }
    }

    // ========================================
    // Session Expiry Handling
    // ========================================

    /// Handle session expiry - clears all auth state. Callers classify
    /// the failure first (only a genuinely expired session lands here);
    /// the async clear also wipes the persistent Tauri store (ADR-010).
    pub async fn handle_session_expiry(&self) {
        tracing::debug!("Handling session expiry - clearing auth state");

        clear_session_async().await;
        self.user.set(None);
        origa::domain::reset_precomputed_store();
        crate::loaders::phrase_data_loader::reset_phrase_precompute_chunks();
        crate::loaders::dictionary::reset_tokenizer_lifecycle();
        self.reset_data_loading_signals();
        self.is_checking_session.set(false);
    }
}

impl Default for AuthStore {
    fn default() -> Self {
        Self::new()
    }
}
