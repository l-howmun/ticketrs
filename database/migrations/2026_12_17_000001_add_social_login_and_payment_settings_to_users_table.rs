use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("password").nullable().change();
            table.string("provider").length(32).nullable();
            table.string("provider_id").nullable();
            table.string("avatar").nullable();
            table.boolean("is_admin").default(false);
            table.string("default_payment_provider").length(32).default("manual_qr");
            table.text("payment_instructions").nullable();
            table.text("payment_gateway_secret").nullable();

            table.unique(["provider", "provider_id"]);
        })
        .await
}
