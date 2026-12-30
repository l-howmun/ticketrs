use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("events", |table| {
            table.string("tax_label").length(32).nullable();
            table.integer("tax_rate_bps").default(0);
            table.boolean("tax_inclusive").default(false);
        })
        .await?;

    tx.schema()
        .alter("orders", |table| {
            table.big_integer("tax_sen").default(0);
        })
        .await?;

    tx.schema()
        .alter("bulk_batches", |table| {
            table.big_integer("tax_sen").default(0);
        })
        .await
}
