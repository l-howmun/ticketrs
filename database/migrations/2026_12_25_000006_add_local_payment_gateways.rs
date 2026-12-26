use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.text("toyyibpay_secret_key").nullable();
            table.string("toyyibpay_category_code").length(64).nullable();
            table.boolean("toyyibpay_sandbox").default(false);
            table.text("billplz_api_key").nullable();
            table.string("billplz_collection_id").length(64).nullable();
            table.text("billplz_x_signature_key").nullable();
            table.boolean("billplz_sandbox").default(false);
        })
        .await?;

    tx.schema()
        .alter("orders", |table| {
            table.string("gateway_bill_id").length(120).nullable();
            table.index(["gateway_bill_id"]);
        })
        .await
}
