//! Structural guard: Android backup exclusion for the legacy plaintext
//! `auth.json` (uwuwu#1903, plan slices S0/S4).
//!
//! Facts this gate pins (verified against the pinned crate sources in
//! Cargo.lock): `tauri-plugin-store 2.4.5` resolves `auth.json` via
//! `BaseDirectory::AppData`, and Tauri 2.11.5 `PathPlugin.getDataDir`
//! returns `activity.dataDir` — the package root. The Auto Backup domain
//! for the package root is `root`; the `file` domain is `getFilesDir()`
//! and would exclude a nonexistent `files/auth.json` while the real
//! plaintext file stays backed up. The gate therefore asserts
//! `domain="root"` in both rule formats (API 31+ `dataExtractionRules`
//! including device-transfer, and pre-31 `fullBackupContent`), rejecting
//! `allowBackup=false` (would kill backup of synced progress, NFT-05).
//!
//! `SecureAuthKv.init` is asserted in `MainActivity.kt` too: a
//! `tauri android init` regeneration overwrites the generated activity
//! and would silently drop the init call — without this assert the
//! breakage surfaces only as a login form on device (plan-review LOW-1).

fn read(relative: &str) -> String {
    let path = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path} must exist: {e}"))
}

const MANIFEST: &str = "gen/android/app/src/main/AndroidManifest.xml";
const MAIN_ACTIVITY: &str = "gen/android/app/src/main/java/net/uwuwu/origa/MainActivity.kt";

#[test]
fn manifest_wires_both_backup_rule_formats() {
    let manifest = read(MANIFEST);
    assert!(
        manifest.contains(r#"android:dataExtractionRules="@xml/data_extraction_rules""#),
        "AndroidManifest.xml must wire dataExtractionRules (API 31+)"
    );
    assert!(
        manifest.contains(r#"android:fullBackupContent="@xml/full_backup_content""#),
        "AndroidManifest.xml must wire fullBackupContent (pre-API 31)"
    );
    assert!(
        !manifest.contains(r#"android:allowBackup="false""#),
        "allowBackup=false would kill backup of synced progress (NFT-05); \
         the targeted root-domain exclusion is the contract"
    );
}

#[test]
fn data_extraction_rules_exclude_auth_json_at_root() {
    let rules = read("gen/android/app/src/main/res/xml/data_extraction_rules.xml");
    let excludes = rules
        .matches(r#"<exclude domain="root" path="auth.json"/>"#)
        .count();
    assert!(
        excludes >= 2,
        "data_extraction_rules.xml must exclude auth.json (domain root) in \
         both cloud-backup and device-transfer, found {excludes}:\n{rules}"
    );
    assert!(
        !rules.contains(r#"domain="file""#),
        "domain file is getFilesDir(); auth.json lives at the package root \
         (domain root):\n{rules}"
    );
}

#[test]
fn full_backup_content_excludes_auth_json_at_root() {
    let rules = read("gen/android/app/src/main/res/xml/full_backup_content.xml");
    assert!(
        rules.contains(r#"<exclude domain="root" path="auth.json"/>"#),
        "full_backup_content.xml must exclude auth.json at domain root:\n{rules}"
    );
}

#[test]
fn main_activity_initializes_secure_auth_kv() {
    let activity = read(MAIN_ACTIVITY);
    assert!(
        activity.contains("SecureAuthKv.init"),
        "MainActivity.onCreate must call SecureAuthKv.init(applicationContext); \
         a tauri android init regeneration must turn this gate red, not \
         silently break secure-store login"
    );
}
