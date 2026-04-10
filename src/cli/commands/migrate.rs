use std::path::PathBuf;

pub async fn run(from_chromadb: PathBuf, to: PathBuf) -> anyhow::Result<()> {
    println!(
        "Migrating from ChromaDB at {} to {}",
        from_chromadb.display(),
        to.display()
    );
    println!("Migration not yet implemented.");
    Ok(())
}
