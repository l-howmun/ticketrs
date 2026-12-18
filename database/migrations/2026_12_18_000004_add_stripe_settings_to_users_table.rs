use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.text("stripe_secret_key").nullable();
            table.text("stripe_webhook_secret").nullable();
        })
        .await
}
