use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("orders", |table| {
            table.timestamp("voided_at").nullable();
            table.text("void_reason").nullable();
            table.boolean("is_comp").default(false);
            table.text("receipt_note").nullable();
            table.string("receipt_image_path").length(255).nullable();
        })
        .await
}
