use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tickets", |table| {
            table.id();
            table.string("code").length(32).unique();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.foreign_id("ticket_tier_id").constrained().cascade_on_delete();
            table.string("attendee_name");
            table.string("attendee_email");
            table.text("qr_payload");
            table.timestamp("checked_in_at").nullable();
            table.timestamps();

            table.index(["event_id", "checked_in_at"]);
            table.index("order_id");
        })
        .await
}
