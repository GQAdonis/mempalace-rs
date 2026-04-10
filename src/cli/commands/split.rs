use std::path::PathBuf;

pub async fn run(dir: PathBuf, dry_run: bool, min_sessions: usize) -> anyhow::Result<()> {
    println!(
        "Splitting transcripts in {} (dry_run={dry_run}, min_sessions={min_sessions})",
        dir.display()
    );
    println!("Split not yet implemented.");
    Ok(())
}
