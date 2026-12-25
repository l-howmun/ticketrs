use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("events", |table| {
            table.integer("max_capacity").nullable();
        })
        .await?;

    tx.schema()
        .alter("ticket_tiers", |table| {
            table.timestamp("sales_start_at").nullable();
            table.timestamp("sales_end_at").nullable();
            table.boolean("is_hidden").default(false);
            table.string("access_code").length(40).nullable();

            table.index(["event_id", "is_hidden"]);
        })
        .await
}
