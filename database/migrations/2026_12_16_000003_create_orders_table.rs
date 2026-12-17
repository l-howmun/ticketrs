use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("orders", |table| {
            table.id();
            table.string("reference").length(32).unique();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.foreign_id("ticket_tier_id").constrained().cascade_on_delete();
            table.string("buyer_name");
            table.string("buyer_email");
            table.integer("quantity");
            table.big_integer("unit_price_sen");
            table.big_integer("total_sen");
            table.string("status").length(24).default("pending");
            table.timestamp("hold_expires_at");
            table.timestamp("paid_at").nullable();
            table.string("payment_provider").length(32).nullable();
            table.string("payment_ref").nullable();
            table.uuid("workflow_run_id").nullable();
            table.timestamps();

            table.index(["event_id", "status"]);
            table.index(["status", "hold_expires_at"]);
        })
        .await
}
