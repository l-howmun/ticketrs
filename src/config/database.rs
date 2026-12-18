use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);

    database
        .add_connection(
            "sqlite",
            ConnectionConfig::new(
                "sqlite://storage/app/ticketrs.sqlite?mode=rwc&journal_mode=wal&synchronous=normal&busy_timeout=5000",
            ),
        )
        .add_connection(
            "postgres",
            ConnectionConfig::new("postgres://postgres@127.0.0.1/ticketrs"),
        )
        .apply_env(env);

    database
}
