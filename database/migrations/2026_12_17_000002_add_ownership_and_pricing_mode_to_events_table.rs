use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("events", |table| {
            table.big_integer("user_id").nullable().index();
            table.boolean("is_free").default(false);
            table.text("payment_instructions").nullable();
        })
        .await
}
