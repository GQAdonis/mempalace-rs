// crates/mempalace-core/src/layers/layer0.rs
use std::path::PathBuf;

/// L0 — Identity layer (~100 tokens).
/// Reads `~/.mempalace/identity.txt`; returns a default string if the file is absent.
/// The returned bool indicates whether the identity file was present.
pub async fn load_identity(path: Option<&std::path::Path>) -> (String, bool) {
    let identity_path = path.map(|p| p.to_path_buf()).unwrap_or_else(|| {
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".mempalace")
            .join("identity.txt")
    });
    match tokio::fs::read_to_string(&identity_path).await {
        Ok(content) => (content, true),
        Err(_) => (
            "# Identity\nNo identity file found at ~/.mempalace/identity.txt.\n".to_string(),
            false,
        ),
    }
}
