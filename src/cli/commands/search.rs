pub async fn run(
    query: String,
    wing: Option<String>,
    room: Option<String>,
    results: usize,
) -> anyhow::Result<()> {
    println!(
        "Searching for: {query} (wing={wing:?}, room={room:?}, n={results}) — not yet wired to backend"
    );
    Ok(())
}
