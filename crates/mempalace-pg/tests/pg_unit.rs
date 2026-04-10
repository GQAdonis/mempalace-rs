use mempalace_pg::PgBackend;

#[test]
fn test_build_search_query_with_wing_filter() {
    let sql = PgBackend::build_search_sql(Some("wing_myapp"), None, None, 5);
    assert!(sql.contains("wing = $2"), "SQL: {sql}");
    assert!(sql.contains("ORDER BY score DESC"), "SQL: {sql}");
    assert!(sql.contains("LIMIT 5"), "SQL: {sql}");
}

#[test]
fn test_build_search_query_no_filter() {
    let sql = PgBackend::build_search_sql(None, None, None, 10);
    assert!(!sql.contains("WHERE"), "SQL should have no WHERE clause: {sql}");
    assert!(sql.contains("LIMIT 10"), "SQL: {sql}");
}

#[test]
fn test_build_search_query_with_room_filter() {
    let sql = PgBackend::build_search_sql(None, Some("auth"), None, 3);
    assert!(sql.contains("room = $2"), "SQL: {sql}");
    assert!(sql.contains("LIMIT 3"), "SQL: {sql}");
}

#[test]
fn test_build_search_query_with_hall_filter() {
    let sql = PgBackend::build_search_sql(None, None, Some("hall_facts"), 7);
    assert!(sql.contains("hall = $2"), "SQL: {sql}");
    assert!(sql.contains("LIMIT 7"), "SQL: {sql}");
}

#[test]
fn test_build_search_query_all_filters() {
    let sql = PgBackend::build_search_sql(Some("w"), Some("r"), Some("h"), 1);
    assert!(sql.contains("wing = $2"), "SQL: {sql}");
    assert!(sql.contains("room = $3"), "SQL: {sql}");
    assert!(sql.contains("hall = $4"), "SQL: {sql}");
    assert!(sql.contains("LIMIT 1"), "SQL: {sql}");
}
