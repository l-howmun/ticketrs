use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("events", |table| {
            table.string("cover_image_path").length(255).nullable();
            table.string("payment_qr_path").length(255).nullable();
        })
        .await?;

    tx.schema()
        .alter("users", |table| {
            table.string("payment_qr_path").length(255).nullable();
        })
        .await
}
