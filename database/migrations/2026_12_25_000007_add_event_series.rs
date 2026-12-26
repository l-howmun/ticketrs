use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("event_series", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("title").length(160);
            table.string("slug").length(180).unique();
            table.string("cadence").length(20);
            table.timestamps();

            table.index(["user_id"]);
        })
        .await?;

    tx.schema()
        .alter("events", |table| {
            table
                .foreign_id("series_id")
                .nullable()
                .references("event_series")
                .null_on_delete();
            table.integer("series_position").nullable();

            table.index(["series_id", "starts_at"]);
        })
        .await
}
