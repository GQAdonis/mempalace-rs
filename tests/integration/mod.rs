// Integration tests — require running Docker services.
// Run with: ./scripts/integration-test.sh
// Or: cargo test --features integration

#[cfg(feature = "integration")]
pub mod surreal_full;
#[cfg(feature = "integration")]
pub mod mcp_full;
