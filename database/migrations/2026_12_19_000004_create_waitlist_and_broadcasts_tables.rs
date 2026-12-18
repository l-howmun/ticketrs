use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("waitlist_entries", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table
                .foreign_id("ticket_tier_id")
                .nullable()
                .references("ticket_tiers")
                .null_on_delete();
            table.text("name");
            table.text("email");
            table.timestamp("notified_at").nullable();
            table.timestamps();

            table.unique(["event_id", "email"]);
            table.index(["event_id", "notified_at"]);
        })
        .await?;

    tx.schema()
        .create("event_broadcasts", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table
                .foreign_id("sender_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.text("subject");
            table.text("body");
            table.integer("recipient_count").default(0);
            table.timestamp("sent_at").nullable();
            table.timestamps();

            table.index(["event_id", "created_at"]);
        })
        .await
}
