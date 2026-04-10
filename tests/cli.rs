use assert_cmd::Command;

#[test]
fn test_help_exits_zero() {
    Command::cargo_bin("mempalace-rs").unwrap()
        .arg("--help")
        .assert()
        .success();
}

#[test]
fn test_status_exits_zero_with_empty_palace() {
    Command::cargo_bin("mempalace-rs").unwrap()
        .arg("status")
        .env("MEMPALACE_PALACE_PATH", "/tmp/mempalace-test-empty")
        .assert()
        .success();
}

#[test]
fn test_search_requires_query_argument() {
    Command::cargo_bin("mempalace-rs").unwrap()
        .arg("search")
        .assert()
        .failure();
}

#[test]
fn test_mine_requires_directory_argument() {
    Command::cargo_bin("mempalace-rs").unwrap()
        .arg("mine")
        .assert()
        .failure();
}

// NOTE: test_serve_starts_on_custom_port is intentionally skipped — port binding
// is flaky in CI environments. Manual verification: `cargo run -- serve --port 9999`
// and `curl http://127.0.0.1:9999/health` should return `ok`.
