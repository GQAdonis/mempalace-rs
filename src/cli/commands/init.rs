use std::path::PathBuf;

pub async fn run(dir: PathBuf) -> anyhow::Result<()> {
    println!("Initializing palace at {}", dir.display());
    std::fs::create_dir_all(&dir)?;
    let identity = dir.join("identity.txt");
    if !identity.exists() {
        std::fs::write(&identity, "# Identity\nThis is my MemPalace.\n")?;
        println!("Created {}", identity.display());
    }
    println!("Palace initialized.");
    Ok(())
}
