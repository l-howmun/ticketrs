use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("orders", |table| {
            table.timestamp("needs_refund_at").nullable();
            table.string("needs_refund_ref").length(128).nullable();
        })
        .await
}
