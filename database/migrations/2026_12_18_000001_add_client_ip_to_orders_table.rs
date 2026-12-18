use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("orders", |table| {
            table.string("client_ip").length(45).nullable();
            table.index(["event_id", "client_ip", "status"]);
        })
        .await
}
