// Build-time code: it panics with a message instead of returning `Result` (the
// contract of `build.rs`); none of it ships in the binary.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[path = "build_config.rs"]
mod build_config;
#[path = "stage_fonts.rs"]
mod stage_fonts;

fn main() {
    handle_i18n();
    handle_lindera_dictionary();
    generate_well_known_meta();
    // The font source depends on the corpus resolver env (cdn_dir):
    // ORIGA_CDN_DIR first, then HOME, then USERPROFILE. Cargo tracks each
    // variable's presence too, so adding, changing or removing any of them
    // re-runs the build script. Without this a corpus or home switch
    // leaves a stale font registry baked into the bundle.
    println!("cargo:rerun-if-env-changed=ORIGA_CDN_DIR");
    println!("cargo:rerun-if-env-changed=HOME");
    println!("cargo:rerun-if-env-changed=USERPROFILE");
    generate_font_registry();
    stage_fonts_for_bundling();
    println!("cargo:rerun-if-changed=build.rs");

    // Version info from CI environment
    let version = option_env!("ORIGA_VERSION").unwrap_or("dev");
    let commit = option_env!("ORIGA_COMMIT").unwrap_or("unknown");
    let build_date = option_env!("ORIGA_BUILD_DATE").unwrap_or("unknown");
    let public_base_url = option_env!("ORIGA_PUBLIC_BASE_URL").unwrap_or("");
    let cdn_base_url = build_config::resolve_cdn(env::var("ORIGA_CDN_BASE_URL").ok().as_deref());
    // http:// is allowed for local backends; resolve_cdn() returns DEFAULT_CDN
    // (https) for empty/unset, so http:// only arrives via explicit override.
    // See ADR-023 §3.
    assert!(
        cdn_base_url.starts_with("https://") || cdn_base_url.starts_with("http://"),
        "ORIGA_CDN_BASE_URL must be an http(s) URL, got: {cdn_base_url}"
    );
    let cdn_region = option_env!("ORIGA_CDN_REGION").unwrap_or("auto");
    let trailbase = build_config::resolve_trailbase(env::var("TRAILBASE_URL").ok().as_deref());
    let api_url = build_config::resolve_api(env::var("ORIGA_API_URL").ok().as_deref());

    println!("cargo:rustc-env=ORIGA_VERSION={}", version);
    println!("cargo:rustc-env=ORIGA_COMMIT={}", commit);
    println!("cargo:rustc-env=ORIGA_BUILD_DATE={}", build_date);
    println!("cargo:rustc-env=ORIGA_PUBLIC_BASE_URL={}", public_base_url);
    println!("cargo:rustc-env=ORIGA_CDN_BASE_URL={}", cdn_base_url);
    println!("cargo:rustc-env=ORIGA_CDN_REGION={}", cdn_region);
    println!("cargo:rustc-env=TRAILBASE_URL={}", trailbase);
    println!("cargo:rustc-env=ORIGA_API_URL={}", api_url);

    // Sentry env vars for the WASM frontend. Single `SENTRY_DSN` from CI is
    // emitted under the crate-scoped name `SENTRY_DSN_UI` (distinguishes from
    // the tauri-native layer in the same Sentry project via the `layer` tag).
    // Empty/unset = Sentry disabled at runtime. `SENTRY_RELEASE_UI` is derived
    // from `ORIGA_VERSION` to guarantee release-name sync with the native
    // layer (ADR-036 §3). See ADR-024 for the env-var read pattern
    // (`env::var()` + `cargo:rustc-env` + `rerun-if-env-changed`). The
    // explicit pattern is preferred over `option_env!` for the empty-string
    // handling it enables (resolve_env, ADR-024) — not for invalidation:
    // modern cargo tracks option_env! reads too, env changes invalidate
    // either way (verified on cargo 1.98, PR #909 probe).
    let sentry_dsn = env::var("SENTRY_DSN").unwrap_or_default();
    let sentry_environment =
        build_config::resolve_sentry_environment(env::var("SENTRY_ENVIRONMENT").ok().as_deref());
    let sentry_release = env::var("ORIGA_VERSION").unwrap_or_else(|_| "dev".into());

    println!("cargo:rustc-env=SENTRY_DSN_UI={sentry_dsn}");
    println!("cargo:rustc-env=SENTRY_ENVIRONMENT_UI={sentry_environment}");
    println!("cargo:rustc-env=SENTRY_RELEASE_UI={sentry_release}");

    // Umami website id by build context (ADR-054; isolation task
    // 20261109071819). `UMAMI_DISABLED=1` compiles the tracker out entirely
    // for CI builds that execute the app (e2e headless runs, android-smoke
    // emulator); otherwise an explicit non-empty `UMAMI_WEBSITE_ID` wins,
    // and the default is picked by build context: real `ORIGA_VERSION`
    // (CI: docker.yml, tauri.yml) → production website, unset/empty/"dev"
    // (all local builds: trunk serve, cargo tauri dev, local e2e, shots) →
    // dev website. The version signal is read via `env::var` (ADR-024
    // pattern — a build-script re-execution re-reads the environment,
    // `rerun-if-env-changed=ORIGA_VERSION` below), not via `option_env!`,
    // whose value is frozen into the compiled build-script binary. The
    // emitted value is read via `env!()` by `core::analytics`; an empty
    // value makes the runtime injection a no-op.
    let umami_website_id = build_config::resolve_umami(
        env::var("UMAMI_DISABLED").ok().as_deref(),
        env::var("UMAMI_WEBSITE_ID").ok().as_deref(),
        env::var("ORIGA_VERSION").ok().as_deref(),
    );
    println!("cargo:rustc-env=UMAMI_WEBSITE_ID={umami_website_id}");
    println!("cargo:rerun-if-env-changed=UMAMI_DISABLED");
    println!("cargo:rerun-if-env-changed=UMAMI_WEBSITE_ID");

    println!("cargo:rerun-if-env-changed=ORIGA_VERSION");
    println!("cargo:rerun-if-env-changed=ORIGA_COMMIT");
    println!("cargo:rerun-if-env-changed=ORIGA_BUILD_DATE");
    println!("cargo:rerun-if-env-changed=ORIGA_PUBLIC_BASE_URL");
    println!("cargo:rerun-if-env-changed=ORIGA_CDN_BASE_URL");
    println!("cargo:rerun-if-env-changed=ORIGA_CDN_REGION");
    println!("cargo:rerun-if-env-changed=TRAILBASE_URL");
    println!("cargo:rerun-if-env-changed=ORIGA_API_URL");
    println!("cargo:rerun-if-env-changed=SENTRY_DSN");
    println!("cargo:rerun-if-env-changed=SENTRY_ENVIRONMENT");
    println!("cargo:rerun-if-changed=build_config.rs");
    println!("cargo:rerun-if-changed=../build_defaults.rs");
    println!("cargo:rerun-if-changed=corpus_dir.rs");
    println!("cargo:rerun-if-changed=stage_fonts.rs");
}

/// Local corpus root (mirrors `origa::corpus::cdn_dir`): `$ORIGA_CDN_DIR`
/// override first, then `~/origa-cdn`. The corpus is machine-local state
/// outside the repository; a build script cannot import the crate, so the
/// resolution contract is mirrored here — keep the two in sync.
fn cdn_dir() -> PathBuf {
    build_config::corpus_dir::resolve_corpus_dir(
        env::var_os("ORIGA_CDN_DIR").as_deref(),
        env::var_os("HOME").as_deref(),
        env::var_os("USERPROFILE").as_deref(),
    )
}

fn handle_i18n() {
    println!("cargo:rerun-if-changed=locales/en.json");
    println!("cargo:rerun-if-changed=locales/ru.json");
    println!("cargo:rerun-if-changed=locales/ko.json");
    println!("cargo:rerun-if-changed=locales/vi.json");

    let i18n_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("i18n");

    let mut cfg = leptos_i18n_build::Config::new("en")
        .expect("Failed to create i18n config")
        .add_locale("ru")
        .expect("Failed to add locale")
        .add_locale("ko")
        .expect("Failed to add locale")
        .add_locale("vi")
        .expect("Failed to add locale");
    // Interpolated params ({{var}}) in t_string!/td_string! (#749 insight
    // panels); without this flag the trait impl for string builders is not
    // generated and parametrized keys fail to compile.
    cfg.options.interpolate_display = true;

    let infos = leptos_i18n_build::TranslationsInfos::parse(cfg)
        .expect("Failed to parse i18n translations");

    infos.emit_diagnostics();
    infos.rerun_if_locales_changed();
    infos
        .generate_i18n_module(i18n_dir)
        .expect("Failed to generate i18n module");
}

fn handle_lindera_dictionary() {
    // The tokenizer dictionary ships as pre-built deflate files in
    // cdn/dictionaries/sudachidict-20260723/ (SudachiDict compiled with the
    // lindera 5.x builder; the lindera 6.x runtime reads the same format —
    // see docs/src/sudachidict.md in the lindera repo).
    // Nothing to build at compile time; verify the files exist so a broken
    // checkout fails fast.
    //
    // The directory name mirrors `origa::domain::tokenizer::SUDACHIDICT_DIR`
    // (a build script cannot import from the crate itself) and the paths in
    // scripts/deploy_cdn.py — bump all three together.
    const SUDACHIDICT_DIR: &str = "sudachidict-20260723";
    let public_dict_dir = cdn_dir().join("dictionaries").join(SUDACHIDICT_DIR);

    let required = [
        "char_def.bin",
        "matrix.mtx",
        "dict.trie",
        "dict.valsidx",
        "dict.vals",
        "unk.bin",
        "dict.wordsidx",
        "dict.words",
        "metadata.json",
    ];

    for file in required {
        if !public_dict_dir.join(file).exists() {
            println!(
                "cargo:warning=Dictionary file missing: {} (cdn/ is gitignored; restore via scripts/deploy_cdn.py)",
                public_dict_dir.join(file).display()
            );
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[allow(non_snake_case)]
struct WellKnownContent {
    #[serde(default)]
    Russian: Option<LanguageContent>,
    #[serde(default)]
    English: Option<LanguageContent>,
    #[serde(default)]
    Korean: Option<LanguageContent>,
    #[serde(default)]
    Vietnamese: Option<LanguageContent>,
}

#[derive(Debug, Deserialize)]
struct LanguageContent {
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: String,
}

#[derive(Debug, Deserialize)]
struct WellKnownSet {
    #[serde(default)]
    content: WellKnownContent,
    #[serde(default)]
    words: Vec<serde_json::Value>,
    #[serde(default)]
    level: String,
}

#[derive(Debug, Serialize)]
struct WellKnownMeta {
    id: String,
    set_type: String,
    level: String,
    title_ru: String,
    title_en: String,
    desc_ru: String,
    desc_en: String,
    title_ko: String,
    desc_ko: String,
    title_vi: String,
    desc_vi: String,
    word_count: usize,
}

fn extract_meta(
    data: &mut WellKnownSet,
    set_id: &str,
    set_type: &str,
    level: &str,
) -> WellKnownMeta {
    data.level = level.to_string();

    let (title_ru, desc_ru) = data
        .content
        .Russian
        .as_ref()
        .map(|r| (r.title.clone(), r.description.clone()))
        .unwrap_or_default();

    let (title_en, desc_en) = data
        .content
        .English
        .as_ref()
        .map(|e| (e.title.clone(), e.description.clone()))
        .unwrap_or_default();

    let (title_ko, desc_ko) = data
        .content
        .Korean
        .as_ref()
        .map(|k| (k.title.clone(), k.description.clone()))
        .unwrap_or_default();

    let (title_vi, desc_vi) = data
        .content
        .Vietnamese
        .as_ref()
        .map(|v| (v.title.clone(), v.description.clone()))
        .unwrap_or_default();

    WellKnownMeta {
        id: set_id.to_string(),
        set_type: set_type.to_string(),
        level: level.to_string(),
        title_ru,
        title_en,
        desc_ru,
        desc_en,
        title_ko,
        desc_ko,
        title_vi,
        desc_vi,
        word_count: data.words.len(),
    }
}

fn load_json(path: &Path) -> WellKnownSet {
    let content =
        fs::read_to_string(path).unwrap_or_else(|_| panic!("Failed to read {}", path.display()));
    serde_json::from_str(&content)
        .unwrap_or_else(|_| panic!("Failed to parse JSON from {}", path.display()))
}

fn generate_well_known_meta() {
    let base_dir = cdn_dir().join("well_known_set");
    let output_file = base_dir.join("well_known_sets_meta.json");

    if !base_dir.exists() {
        return;
    }

    // Watch each child only if it exists: a rerun-if-changed path that does
    // not exist makes cargo re-dirty the build script on EVERY invocation
    // ("Dirty ... the file X is missing", observed on cargo 1.98 — same
    // failure class as cdn/fonts before PR #909; a partial or stale corpus
    // snapshot would poison the cache the same way). A single watch on the
    // base dir is NOT an option here: cargo fingerprints watched paths before
    // the script runs, and this script writes well_known_sets_meta.json INTO
    // the watched dir, so the next invocation would always see the dir as
    // changed — an ever-dirty loop (verified live on cargo 1.98). The list is
    // the generator's input contract: a newly introduced child kind needs a
    // build.rs change anyway, so it lands in both lists together.
    for child in [
        "jlpt_n5.json",
        "jlpt_n4.json",
        "jlpt_n3.json",
        "jlpt_n2.json",
        "jlpt_n1.json",
        "migii",
        "minna_n5",
        "minna_n4",
        "minna_n3",
        "minna_n2",
        "spy_family",
        "duolingo",
        "irodori_nyuumon",
        "irodori_shokyuu1",
        "irodori_shokyuu2",
    ] {
        let path = base_dir.join(child);
        if path.exists() {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }

    let mut meta_list: Vec<WellKnownMeta> = Vec::new();
    collect_jlpt_metas(&base_dir, &mut meta_list);
    collect_step_metas(&base_dir, &mut meta_list);
    collect_migii_metas(&base_dir, &mut meta_list);
    for kind in &DIR_KINDS {
        collect_dir_metas(&base_dir, kind, &mut meta_list);
    }
    collect_duolingo_metas(&base_dir, &mut meta_list);

    // Sort by ID
    meta_list.sort_by(|a, b| a.id.cmp(&b.id));

    // Write output
    let output = serde_json::to_string_pretty(&meta_list).expect("Failed to serialize meta list");
    fs::write(&output_file, output).expect("Failed to write output file");

    println!(
        "cargo:warning=Generated {} meta entries to {}",
        meta_list.len(),
        output_file.display()
    );
}

/// One declarative directory child of `well_known_set/`: a directory scanned
/// for `.json` set files, optionally filtered by a filename prefix. The table
/// is the generation-side twin of the watch list in
/// `generate_well_known_meta`: a newly introduced child kind lands in both
/// lists together.
struct DirKind {
    dir: &'static str,
    /// Filename prefix filter; `None` = every `.json` in the dir (spy_family).
    prefix: Option<&'static str>,
    set_type: &'static str,
    level: &'static str,
}

const DIR_KINDS: [DirKind; 8] = [
    DirKind {
        dir: "minna_n5",
        prefix: Some("minna_n5_"),
        set_type: "MinnaNoNihongo",
        level: "N5",
    },
    DirKind {
        dir: "minna_n4",
        prefix: Some("minna_n4_"),
        set_type: "MinnaNoNihongo",
        level: "N4",
    },
    DirKind {
        dir: "minna_n3",
        prefix: Some("minna_n3_"),
        set_type: "MinnaNoNihongo",
        level: "N3",
    },
    DirKind {
        dir: "minna_n2",
        prefix: Some("minna_n2_"),
        set_type: "MinnaNoNihongo",
        level: "N2",
    },
    DirKind {
        dir: "irodori_nyuumon",
        prefix: Some("irodori_nyuumon_"),
        set_type: "Irodori",
        level: "N5",
    },
    DirKind {
        dir: "irodori_shokyuu1",
        prefix: Some("irodori_shokyuu1_"),
        set_type: "Irodori",
        level: "N4",
    },
    DirKind {
        dir: "irodori_shokyuu2",
        prefix: Some("irodori_shokyuu2_"),
        set_type: "Irodori",
        level: "N4",
    },
    DirKind {
        dir: "spy_family",
        prefix: None,
        set_type: "SpyFamily",
        level: "N3",
    },
];

/// Collect meta for the flat per-level files: `jlpt_nN.json` next to the
/// output file.
fn collect_jlpt_metas(base_dir: &Path, meta_list: &mut Vec<WellKnownMeta>) {
    let jlpt_files = [
        ("jlpt_n5.json", "jlpt_n5", "N5"),
        ("jlpt_n4.json", "jlpt_n4", "N4"),
        ("jlpt_n3.json", "jlpt_n3", "N3"),
        ("jlpt_n2.json", "jlpt_n2", "N2"),
        ("jlpt_n1.json", "jlpt_n1", "N1"),
    ];

    for (filename, set_id, level) in &jlpt_files {
        let path = base_dir.join(filename);
        if path.exists() {
            let mut data = load_json(&path);
            meta_list.push(extract_meta(&mut data, set_id, "Jlpt", level));
        }
    }
}

/// Collect meta for the Origa step sets (uwuwu#3164): flat `step_*.json`
/// next to the output file, written by `utils build-step-sets`. The set id
/// is the file stem, the reference `level` comes from the file itself.
fn collect_step_metas(base_dir: &Path, meta_list: &mut Vec<WellKnownMeta>) {
    let Ok(entries) = std::fs::read_dir(base_dir) else {
        return;
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("step_") && name.ends_with(".json"))
        })
        .collect();
    files.sort();
    for path in files {
        println!("cargo:rerun-if-changed={}", path.display());
        let set_id = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("step");
        let mut data = load_json(&path);
        let level = data.level.clone();
        meta_list.push(extract_meta(&mut data, set_id, "Step", &level));
    }
}

/// Collect meta for the migii sets: `migii/{level}/migii_{level}_{i}.json`
/// numbered `1..=count` per level.
fn collect_migii_metas(base_dir: &Path, meta_list: &mut Vec<WellKnownMeta>) {
    let migii_configs = [
        ("n5", 20, "N5"),
        ("n4", 11, "N4"),
        ("n3", 31, "N3"),
        ("n2", 31, "N2"),
        ("n1", 56, "N1"),
    ];

    for (level_id, count, level) in &migii_configs {
        for i in 1..=*count {
            let filename = format!("migii/{}/migii_{}_{}.json", level_id, level_id, i);
            let path = base_dir.join(&filename);
            if path.exists() {
                let mut data = load_json(&path);
                let set_id = format!("migii_{}_{}", level_id, i);
                meta_list.push(extract_meta(&mut data, &set_id, "Migii", level));
            }
        }
    }
}

/// Collect meta for one dir-kind child: the sorted `.json` set files of
/// `{base_dir}/{kind.dir}`, filtered by the filename prefix when one is set.
/// Set id is the file stem.
fn collect_dir_metas(base_dir: &Path, kind: &DirKind, meta_list: &mut Vec<WellKnownMeta>) {
    let dir = base_dir.join(kind.dir);
    if !dir.exists() {
        return;
    }
    let mut entries: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.path()
                .extension()
                .map(|ext| ext == "json")
                .unwrap_or(false)
        })
        .collect();
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        let path = entry.path();
        if let Some(prefix) = kind.prefix {
            let name_matches = path
                .file_name()
                .map(|n| n.to_string_lossy().starts_with(prefix))
                .unwrap_or(false);
            if !name_matches {
                continue;
            }
        }
        let mut data = load_json(&path);
        let set_id = path.file_stem().unwrap().to_string_lossy().to_string();
        meta_list.push(extract_meta(&mut data, &set_id, kind.set_type, kind.level));
    }
}

/// Collect meta for the duolingo sets: `{duolingo}/{parent}/{stem}.json` two
/// levels deep; the level comes from the content file itself and an invalid
/// value is warned about and skipped.
fn collect_duolingo_metas(base_dir: &Path, meta_list: &mut Vec<WellKnownMeta>) {
    let duolingo_dir = base_dir.join("duolingo");
    if !duolingo_dir.exists() {
        return;
    }
    let mut entries: Vec<_> = fs::read_dir(&duolingo_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .collect();
    entries.sort_by_key(|e| e.file_name());

    for subdir_entry in entries {
        let subdir = subdir_entry.path();
        let mut json_entries: Vec<_> = fs::read_dir(&subdir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .map(|ext| ext == "json")
                    .unwrap_or(false)
            })
            .collect();
        json_entries.sort_by_key(|e| e.file_name());

        for json_entry in json_entries {
            let path = json_entry.path();
            let stem = path.file_stem().unwrap().to_string_lossy();
            let parent_name = path
                .parent()
                .unwrap()
                .file_name()
                .unwrap()
                .to_string_lossy();

            let mut data = load_json(&path);

            // Level comes from the content file's own `level` field
            // (corpus ground truth: Section/Модуль 1-3 → N5, 4 → N4,
            // 5-6 → N3). Title parsing was removed: RU-series English
            // titles carry both tokens ("Module 5 Section 16"), so the
            // heuristic read the sub-unit number — 55 sets were dropped
            // and 66 tagged with their unit's level instead of their
            // module's.
            let level = data.level.trim().to_string();
            if !matches!(level.as_str(), "N5" | "N4" | "N3") {
                println!(
                    "cargo:warning=Skipping duolingo set: invalid level {:?} for duolingo/{parent_name}/{stem}",
                    level
                );
                continue;
            }

            let set_id = format!("duolingo_{}_{}", parent_name, stem);
            let set_type = if stem.contains("_en_") {
                "DuolingoEn"
            } else {
                "DuolingoRu"
            };

            meta_list.push(extract_meta(&mut data, &set_id, set_type, &level));
        }
    }
}

/// Emit `OUT_DIR/fonts.rs` enumerating the subset woff2 files in `cdn/fonts/`.
///
/// Each file is named `<logical>-<sha8>.woff2` (content hash, see
/// `scripts/subset_fonts.py`). The hash suffix is the CDN cache-bust key: a
/// regenerated subset yields a new hash → new URL, so immutable edge caches
/// can never serve a stale font (PR #182 class).
///
/// The generated module exposes `FONT_FILES: &[(&str, &str)]` mapping the
/// logical name (used by `font_face_css`) to the on-CDN filename. When
/// `cdn/fonts/` is absent the array is empty, so the app degrades gracefully
/// (no @font-face injected, system fallback) instead of failing to build.
fn generate_font_registry() {
    let fonts_dir = cdn_dir().join("fonts");
    let out_dir = env::var("OUT_DIR").unwrap();
    let out_file = Path::new(&out_dir).join("fonts.rs");

    // The watch is emitted only for an existing dir. A rerun-if-changed path
    // that does not exist makes cargo re-dirty the build script on EVERY
    // invocation ("Dirty ... the file `cdn/fonts` is missing", observed on
    // cargo 1.98): the whole crate then recompiles per build in fresh
    // worktrees, where `cdn/` is gitignored. Trade-off of skipping the watch:
    // fonts restored into an existing worktree are picked up on the next
    // build.rs rerun (any source/env change), not by the appearance itself —
    // same trade-off as the corpus watch in generate_well_known_meta.
    if fonts_dir.is_dir() {
        println!("cargo:rerun-if-changed={}", fonts_dir.display());
    }

    let mut entries: Vec<(String, String)> = Vec::new();
    if fonts_dir.is_dir() {
        let mut names: Vec<_> = fs::read_dir(&fonts_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().to_str().map(str::to_owned))
            .filter(|n| n.ends_with(".woff2"))
            .collect();
        names.sort();
        for filename in names {
            let logical = strip_hash_suffix(&filename);
            entries.push((logical, filename));
        }
    }

    let mut src = String::from("pub static FONT_FILES: &[(&str, &str)] = &[\n");
    for (logical, filename) in &entries {
        src.push_str(&format!("    (\"{logical}\", \"{filename}\"),\n"));
    }
    src.push_str("];\n");
    fs::write(&out_file, src).expect("Failed to write fonts.rs");
    println!(
        "cargo:warning=Registered {} font file(s) to {}",
        entries.len(),
        out_file.display()
    );
}

/// Reduce `<logical>-<sha8>.woff2` to `<logical>` by stripping the trailing
/// 8-hex-char content hash. Falls back to the full stem if the suffix does not
/// match the expected hash shape (defensive: malformed filenames stay visible).
fn strip_hash_suffix(filename: &str) -> String {
    let stem = filename.trim_end_matches(".woff2");
    match stem.rsplit_once('-') {
        Some((head, tail)) if tail.len() == 8 && tail.chars().all(|c| c.is_ascii_hexdigit()) => {
            head.to_owned()
        },
        _ => stem.to_owned(),
    }
}

/// Copy the canonical `cdn/fonts/*.woff2` into `origa_ui/public/fonts/` so the
/// existing trunk `copy-dir href="public"` serves them at `/fonts/` on the
/// local origin (Tauri builds, first-launch offline CJK). The copy routine is
/// shared with the `origa-stage-fonts` binary that trunk runs first through
/// the `[[hooks]] stage = "pre_build"` hook in `Trunk.toml`: trunk copies `public/` into the dist
/// before this script runs on a first build, so the hook owns the cold start
/// and this script owns incremental cargo rebuilds inside one trunk session.
///
/// Idempotent: re-runs only when `cdn/fonts/` changes (`rerun-if-changed`), and
/// only rewrites a target file when its bytes differ from the source, so
/// incremental trunk rebuilds are not invalidated by no-op copies.
fn stage_fonts_for_bundling() {
    let src_dir = cdn_dir().join("fonts");
    let dest_dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("public")
        .join("fonts");

    if !src_dir.is_dir() {
        // cdn/fonts/ absent (e.g. fresh checkout without CDN assets): font_face
        // degrades to FONT_FILES empty -> system fallback. Do not fail the build.
        //
        // No rerun-if-changed either (see generate_font_registry): a watched
        // but missing path re-dirties the build script on every invocation.
        return;
    }

    println!("cargo:rerun-if-changed={}", src_dir.display());

    let staged = stage_fonts::stage_fonts(&src_dir, &dest_dir)
        .unwrap_or_else(|e| panic!("Failed to stage bundled fonts: {e}"));

    println!(
        "cargo:warning=Staged {} bundled font(s) into public/fonts/",
        staged
    );
}
