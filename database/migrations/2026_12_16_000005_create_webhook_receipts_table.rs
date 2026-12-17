use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("webhook_receipts", |table| {
            table.id();
            table.string("provider").length(32);
            table.string("idempotency_key");
            table.string("order_reference").length(32);
            table.text("payload");
            table.timestamp("processed_at");
            table.timestamps();

            table.unique(["provider", "idempotency_key"]);
        })
        .await
}
