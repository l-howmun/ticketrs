use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("event_addons", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.string("name").length(120);
            table.string("description").length(300).nullable();
            table.big_integer("price_sen").default(0);
            table.integer("capacity").nullable();
            table.integer("remaining").nullable();
            table.integer("max_per_order").default(5);
            table.integer("sort_order").default(0);
            table.boolean("is_active").default(true);
            table.timestamps();

            table.index(["event_id", "is_active", "sort_order"]);
        })
        .await?;

    tx.schema()
        .create("order_addons", |table| {
            table.id();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table
                .foreign_id("event_addon_id")
                .nullable()
                .references("event_addons")
                .null_on_delete();
            table.string("addon_name").length(120);
            table.big_integer("unit_price_sen");
            table.integer("quantity");
            table.big_integer("total_sen");
            table.timestamps();

            table.index(["order_id"]);
            table.index(["event_addon_id"]);
        })
        .await?;

    tx.schema()
        .alter("orders", |table| {
            table.big_integer("addons_total_sen").default(0);
        })
        .await
}
