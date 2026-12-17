use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ticket_tiers", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("description").nullable();
            table.big_integer("price_sen").default(0);
            table.integer("capacity");
            table.integer("remaining");
            table.integer("max_per_order").default(5);
            table.integer("sort_order").default(0);
            table.timestamps();

            table.index(["event_id", "sort_order"]);
        })
        .await
}
