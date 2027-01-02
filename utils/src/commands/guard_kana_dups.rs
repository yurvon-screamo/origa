use origa::domain::OrigaError;
use std::path::PathBuf;

/// Kana-duplicate guard (uwuwu#3599): filters hole-fill candidates before
/// they are written into a dictionary chunk. Reads the corpus, writes only
/// the named output paths.
pub fn run_guard_kana_dups(
    input: PathBuf,
    output: PathBuf,
    report: PathBuf,
    cdn_dir: Option<PathBuf>,
) -> Result<(), OrigaError> {
    let resolved = match &cdn_dir {
        Some(dir) => dir.clone(),
        None => origa::corpus::cdn_dir(),
    };
    let summary = utils::kana_dup_guard::run_guard(&input, &output, &report, &resolved, None)?;
    println!(
        "guard-kana-dups: candidates={} accepted={} rejected={} accepted_warn={} sudachi_pairs={} sudachi_residue={}",
        summary.total,
        summary.accepted,
        summary.rejected,
        summary.accepted_warn,
        summary.sudachi_pairs,
        summary.sudachi_residue
    );
    Ok(())
}
