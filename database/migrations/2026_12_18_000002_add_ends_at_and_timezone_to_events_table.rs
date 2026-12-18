use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("events", |table| {
            table.timestamp("ends_at").nullable();
            table.string("timezone").length(64).default("Asia/Kuala_Lumpur");
        })
        .await
}
