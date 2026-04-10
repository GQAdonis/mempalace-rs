use std::path::PathBuf;

pub async fn run(dir: PathBuf, mode: String, wing: Option<String>) -> anyhow::Result<()> {
    println!(
        "Mining {} (mode={}, wing={:?}) — not yet wired to backend",
        dir.display(),
        mode,
        wing
    );
    Ok(())
}
