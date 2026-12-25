use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("events", |table| {
            table.boolean("send_reminders").default(true);
        })
        .await?;

    tx.schema()
        .alter("tickets", |table| {
            table.timestamp("reminder_sent_at").nullable();

            table.index(["event_id", "reminder_sent_at"]);
        })
        .await?;

    tx.schema()
        .create("webhook_endpoints", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.string("url").length(500);
            table.text("signing_secret");
            table.text("events_json");
            table.boolean("is_active").default(true);
            table.string("description").length(160).nullable();
            table.timestamps();

            table.index(["event_id", "is_active"]);
        })
        .await?;

    tx.schema()
        .create("webhook_deliveries", |table| {
            table.id();
            table.foreign_id("webhook_endpoint_id").constrained().cascade_on_delete();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.string("delivery_id").length(40).unique();
            table.string("event_type").length(40);
            table.text("payload_json");
            table.string("status").length(20).default("pending");
            table.integer("attempts").default(0);
            table.integer("response_status").nullable();
            table.string("response_excerpt").length(500).nullable();
            table.string("error_message").length(500).nullable();
            table.timestamp("last_attempted_at").nullable();
            table.timestamp("delivered_at").nullable();
            table.timestamps();

            table.index(["event_id", "created_at"]);
            table.index(["webhook_endpoint_id", "created_at"]);
        })
        .await
}
