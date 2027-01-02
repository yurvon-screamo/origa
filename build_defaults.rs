//! Shared build-time production defaults for hosts needed by BOTH the `tauri`
//! and `origa_ui` build scripts.
//!
//! Single source of truth for `DEFAULT_TRAILBASE` and `DEFAULT_CDN`,
//! `#[path]`-included by both `tauri/build_config.rs` and
//! `origa_ui/build_config.rs`. Build scripts cannot `use` workspace crates —
//! they compile with `std` + `[build-dependencies] only — so the existing
//! `#[path]`-include pattern (see `tauri/build.rs:20-21`) is reused instead of
//! introducing a workspace crate.
//!
//! `DEFAULT_LANDING` stays local to `tauri/build_config.rs` because only the
//! `tauri` build script references the landing host (for CSP injection).
//! Moving it here would create an unused constant inside the `origa_ui` build
//! binary — and the project forbids dead-code allow attributes (see `AGENTS.md`).
//! See ADR-020 (TRAILBASE) and ADR-023 (CDN) for the full rationale.

/// Production TrailBase URL. Used as the fallback when the `TRAILBASE_URL` env
/// var is unset OR empty (an empty value previously produced a relative fetch
/// URL the WebView resolved against its own origin — see ADR-020).
pub(crate) const DEFAULT_TRAILBASE: &str = "https://app.origa.uwuwu.net";

/// Production CDN base URL. Used as the fallback when the
/// `ORIGA_CDN_BASE_URL` env var is unset OR empty. An empty value previously
/// produced relative fetch URLs (`/grammar/grammar_v3.json`) that the WebView
/// resolved against its own origin (`tauri.localhost`) instead of the CDN,
/// causing resources to be served from the local bundle and wrapped in blob
/// URLs by `CacheFirstCdnProvider`. See ADR-023.
///
/// `origa.jp` is the main CDN name since origa#3235; the previous name
/// `s3.origa.uwuwu.net` keeps serving older releases (JP-3235-3). The app
/// host stays on `uwuwu.net` by the owner's decision of 29.12.2026.
pub(crate) const DEFAULT_CDN: &str = "https://s3.origa.jp";

/// Production MCP backend (OAuth authorization server) URL. Used as the
/// fallback when the `ORIGA_API_URL` env var is unset OR empty. The UI
/// bridge and the consent/connections screens talk to this host
/// (task origa#3581); the old UI leg bakes it too, where the bridge code
/// stays dormant until an external `next` arrives.
pub(crate) const DEFAULT_API: &str = "https://api.origa.jp";
