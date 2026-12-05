//! Tests only ever use a database server on this machine. This runs before any test and replaces
//! `DATABASE_URL` (which `.env` points at Neon, and which `sqlx::test` reads) with
//! `TEST_DATABASE_URL`, or the local Docker database when that is not set.

use sqlx::postgres::PgConnectOptions;

const LOCAL: &str = "postgres://frames:frames@localhost:5432/frames";

fn is_local(url: &str) -> bool {
    url.parse::<PgConnectOptions>()
        .is_ok_and(|o| matches!(o.get_host(), "localhost" | "127.0.0.1" | "::1" | "[::1]"))
}

#[ctor::ctor(unsafe)]
fn use_the_local_database() {
    dotenvy::dotenv().ok();
    let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| LOCAL.into());
    if !is_local(&url) {
        // Not a panic: nothing may run, and there is no test to report it yet.
        eprintln!("Tests refused: TEST_DATABASE_URL must be a database on this machine.");
        std::process::exit(1);
    }
    std::env::set_var("DATABASE_URL", url);
    std::env::remove_var("DATABASE_URL_UNPOOLED");
}

#[test]
fn only_this_machine_counts_as_local() {
    assert!(is_local(LOCAL));
    assert!(!is_local(
        "postgresql://u:p@ep-example.aws.neon.tech/frames?sslmode=require"
    ));
    assert!(!is_local(
        "postgres://u:p@localhost/frames?host=db.neon.tech"
    ));
}
