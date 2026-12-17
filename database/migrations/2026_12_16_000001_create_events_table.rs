use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("events", |table| {
            table.id();
            table.string("title");
            table.string("slug").unique();
            table.text("description");
            table.string("venue");
            table.string("city");
            table.timestamp("starts_at");
            table.string("currency").length(8).default("MYR");
            table.string("organizer_name");
            table.string("payment_provider").length(32).default("sandbox");
            table.string("payment_reference").nullable();
            table.boolean("published").default(true);
            table.timestamps();

            table.index(["published", "starts_at"]);
        })
        .await
}
