use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.text("hitpay_api_key").nullable();
            table.text("hitpay_webhook_salt").nullable();
            table.boolean("hitpay_sandbox").default(false);
            table.string("billing_entity_name").length(160).nullable();
            table.string("billing_tax_id").length(80).nullable();
            table.text("billing_address").nullable();
            table.string("invoice_prefix").length(20).nullable();
        })
        .await
}
