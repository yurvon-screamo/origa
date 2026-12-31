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

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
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
    // Per-section counts (review round 1 closure, plan review): a bare
    // whole-file count would pass with both excludes inside cloud-backup
    // and device-transfer silently uncovered.
    for section in ["cloud-backup", "device-transfer"] {
        let open = format!("<{section}>");
        let close = format!("</{section}>");
        let body = rules
            .split(&open)
            .nth(1)
            .and_then(|rest| rest.split(&close).next())
            .unwrap_or_else(|| {
                panic!("data_extraction_rules.xml must contain a <{section}> block:\n{rules}")
            });
        assert!(
            body.contains(r#"<exclude domain="root" path="auth.json"/>"#),
            "data_extraction_rules.xml <{section}> must exclude auth.json (domain root):\n{rules}"
        );
    }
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
    assert!(
        !rules.contains(r#"domain="file""#),
        "domain file is getFilesDir(); auth.json lives at the package root \
         (domain root), symmetrically to data_extraction_rules.xml:\n{rules}"
    );
}

#[test]
fn secure_auth_kv_kotlin_keeps_ciphertext_out_of_backup() {
    // Tester pin (uwuwu#1903, S6 contract): the Android secure backend has
    // no host-side unit tests (it needs the emulator), so the properties
    // that keep the session out of backup and fail-closed are pinned
    // structurally here — a regression to a backup-visible directory or a
    // dropped fsync must turn this gate red, not a device canary.
    let kv = read("gen/android/app/src/main/java/net/uwuwu/origa/SecureAuthKv.kt");
    // Live-code-line anchored (not a substring anywhere): the file header
    // comment names noBackupFilesDir, so a whole-file contains would stay
    // green after a regression to filesDir (reviewer round-1 pattern).
    let has_live_nobackup_line = kv.lines().any(|line| {
        let trimmed = line.trim();
        !trimmed.starts_with("//") && trimmed.contains("context().noBackupFilesDir")
    });
    assert!(
        has_live_nobackup_line,
        "SecureAuthKv must store ciphertext under noBackupFilesDir \
         (outside Auto Backup / device transfer by platform definition):\n{kv}"
    );
    // Live-line anchored like the noBackupFilesDir assert above: the file
    // header doc comment names AndroidKeyStore, so whole-file substrings
    // would stay green through a store regression (test review round 4).
    assert!(
        live_lines_containing(&kv, "AndroidKeyStore")
            .next()
            .is_some()
            && live_lines_containing(&kv, "\"origa_auth_kv\"")
                .next()
                .is_some(),
        "SecureAuthKv key must live in AndroidKeyStore under the origa_auth_kv alias:\n{kv}"
    );
    assert!(
        live_lines_containing(&kv, "AES/GCM/NoPadding")
            .next()
            .is_some()
            && live_lines_containing(&kv, "AEADBadTagException")
                .next()
                .is_some(),
        "SecureAuthKv must be AES-GCM and map tag failure to DecryptException \
         (Rust AuthStoreError::Decrypt):\n{kv}"
    );
    let sync_at = kv
        .find("out.fd.sync()")
        .expect("SecureAuthKv.set must fsync the temp file before rename");
    let rename_at = kv
        .find("renameTo(target)")
        .expect("SecureAuthKv.set must atomically rename the synced temp file");
    assert!(
        sync_at < rename_at,
        "fd.sync() must precede renameTo: a bare rename can survive a power \
         loss as a zero-length ciphertext (Decrypt wipe on next launch)"
    );
    for backup_visible in ["getExternalFilesDir", "externalCacheDir", "cacheDir"] {
        assert!(
            !kv.contains(backup_visible),
            "SecureAuthKv must not write session ciphertext to {backup_visible} \
             (backup-visible location):\n{kv}"
        );
    }
}

#[test]
fn proguard_keeps_jni_visible_secure_auth_kv() {
    // Tester pin (uwuwu#1903, S6 live find): the release build minifies
    // (build.gradle.kts release isMinifyEnabled=true). SecureAuthKv's
    // get/set/delete/init are reachable only from Rust via JNI by class
    // and method NAME, so R8 strips the whole class body as unreferenced
    // (verified live in the CI release APK dex: class present, zero
    // methods) — every auth_store call then fails Backend fail-closed:
    // no migration, no persisted login session on release Android.
    // The keep rules must pin the class and its JNI-visible members
    // against both stripping and renaming.
    let proguard = read("gen/android/app/proguard-rules.pro");
    // Independent full-line asserts (plan review round 3, Low): a bare
    // `-keep class X` prefix or crediting the outer SecureAuthKv rule
    // for DecryptException would let the pin stay green while R8 strips
    // members again — each rule must appear complete, with `{ *; }`.
    for rule in [
        "-keep class net.uwuwu.origa.SecureAuthKv { *; }",
        "-keep class net.uwuwu.origa.SecureAuthKv$DecryptException { *; }",
        // Same mechanism, same fix push (tester NOTICED on the release
        // dex: takePending renamed to `a`): ShareBuffer is resolved
        // from Rust by name (share_intake.rs take_android_pending).
        "-keep class net.uwuwu.origa.ShareBuffer { *; }",
    ] {
        assert!(
            proguard.contains(rule),
            "proguard-rules.pro must contain the full keep rule `{rule}` \
             (JNI-resolved by name; R8 strips/renames members in release \
             without the complete rule, DecryptException included — the \
             Rust side maps it by name to AuthStoreError::Decrypt):\n{proguard}"
        );
    }
}

#[test]
fn jni_forname_signature_exists_on_android() {
    // Tester pin (uwuwu#1903, delta round 2 live find): resolve_class in
    // secure_kv_android.rs (and the same helper pattern in
    // share_intake.rs) called Class.forName with the signature
    // "(Ljava/lang/String;Ljava/lang/ClassLoader;)Ljava/lang/Class;" —
    // that overload does NOT exist (android.jar java/lang/Class carries
    // only the 1-arg and 3-arg (String,boolean,ClassLoader) forms), so
    // GetStaticMethodID threw NoSuchMethodError on every auth_store call
    // and the secure backend returned Backend fail-closed on ALL builds:
    // no migration, no persisted session (live on emulator API 35:
    // zero auth-file syscalls under strace). The 3-arg form is the only
    // loader-taking overload that exists; pin both call sites to it.
    for source in ["src/secure_kv_android.rs", "src/share_intake.rs"] {
        let rs = read(source);
        assert!(
            rs.contains("(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;"),
            "{source} must resolve classes via the existing 3-arg \
             Class.forName(String, boolean, ClassLoader) signature:\n{rs}"
        );
        assert!(
            !rs.contains("(Ljava/lang/String;Ljava/lang/ClassLoader;)Ljava/lang/Class;"),
            "{source} must not call the nonexistent 2-arg Class.forName \
             overload (NoSuchMethodError on every JNI resolve):\n{rs}"
        );
    }
}

/// A line that is code, not a comment: excludes `//`, `/*` and block
/// comment interior lines (`* ...`). Structural pins must anchor here —
/// a whole-file substring is satisfied by the file's own doc comment.
fn is_live_line(line: &str) -> bool {
    let trimmed = line.trim();
    !(trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*'))
}

fn live_lines_containing<'a>(haystack: &'a str, needle: &str) -> impl Iterator<Item = &'a str> {
    haystack
        .lines()
        .filter(move |line| is_live_line(line) && line.contains(needle))
}

#[test]
fn ios_keychain_items_are_this_device_only() {
    // Tester pin (uwuwu#1903, S3 contract): the iOS Keychain backend is
    // cfg(ios)-only and untestable on the host; its backup exclusion rests
    // on the accessibility attribute. Pin it structurally so a change to a
    // migratable accessibility level turns this gate red instead of
    // silently putting the session into iCloud/device backups.
    //
    // Strengthened after test review (round 4, Common): the positive
    // assert was a whole-file substring satisfied by the doc comment, and
    // the negative list missed bare `kSecAttrAccessibleAlways` — mutating
    // declaration + use site to Always stayed green. Positive is now
    // anchored to live declaration AND use lines; the negative check is
    // by exact identifier token on live lines, which also disarms the
    // prefix trap (bare WhenUnlocked vs ...ThisDeviceOnly) that forced
    // the old list to skip entries.
    let ios = read("src/secure_kv_ios.rs");
    let live_uses: Vec<&str> =
        live_lines_containing(&ios, "kSecAttrAccessibleWhenUnlockedThisDeviceOnly").collect();
    assert!(
        live_uses.len() >= 2,
        "iOS Keychain items must use WhenUnlockedThisDeviceOnly on live \
         declaration and use lines (never migrated via backup/restore); \
         found {} live lines:\n{ios}",
        live_uses.len()
    );
    const MIGRATABLE_TOKENS: [&str; 5] = [
        "kSecAttrAccessibleAlways",
        "kSecAttrAccessibleAlwaysThisDeviceOnly",
        "kSecAttrAccessibleAfterFirstUnlock",
        "kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly",
        "kSecAttrAccessibleWhenUnlocked",
    ];
    for line in ios.lines().filter(|line| is_live_line(line)) {
        for token in line.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
            assert!(
                !MIGRATABLE_TOKENS.contains(&token),
                "iOS Keychain must not use migratable accessibility {token} \
                 (session would enter backups):\n{ios}"
            );
        }
    }
    assert!(
        live_lines_containing(&ios, "NSURLIsExcludedFromBackupKey")
            .next()
            .is_some(),
        "the legacy auth.json must be excluded from iOS backup on a live \
         code line before the first legacy read (migration window, \
         COMMON-2):\n{ios}"
    );
}

#[test]
fn main_activity_initializes_secure_auth_kv() {
    let activity = read(MAIN_ACTIVITY);
    // Anchored to a real call line, not a substring anywhere: a mention
    // in a comment must not satisfy the gate (plan review round).
    let has_call_line = activity.lines().any(|line| {
        let trimmed = line.trim();
        !trimmed.starts_with("//") && trimmed.contains("SecureAuthKv.init(applicationContext)")
    });
    assert!(
        has_call_line,
        "MainActivity.onCreate must call SecureAuthKv.init(applicationContext) \
         on a live code line; a tauri android init regeneration must turn \
         this gate red, not silently break secure-store login"
    );
}
