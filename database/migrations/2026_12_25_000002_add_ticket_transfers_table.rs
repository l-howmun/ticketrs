use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("tickets", |table| {
            table.integer("transfer_count").default(0);
            table.timestamp("transferred_at").nullable();

            table.index("attendee_email");
        })
        .await?;

    tx.schema()
        .create("ticket_transfers", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.foreign_id("ticket_id").constrained().cascade_on_delete();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table
                .foreign_id("actor_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("actor_label").length(120);
            table.string("previous_code").length(32);
            table.string("new_code").length(32);
            table.string("from_name").length(120);
            table.string("from_email").length(160);
            table.string("to_name").length(120);
            table.string("to_email").length(160);
            table.timestamp("transferred_at");
            table.timestamps();

            table.index(["event_id", "transferred_at"]);
            table.index(["ticket_id", "transferred_at"]);
        })
        .await
}
