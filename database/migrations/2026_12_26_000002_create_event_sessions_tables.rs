use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("event_sessions", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.string("name").length(120);
            table.string("description").length(300).nullable();
            table.string("location").length(160).nullable();
            table.timestamp("starts_at").nullable();
            table.timestamp("ends_at").nullable();
            table
                .foreign_id("allowed_tier_id")
                .nullable()
                .references("ticket_tiers")
                .null_on_delete();
            table.integer("sort_order").default(0);
            table.timestamps();

            table.index(["event_id", "sort_order"]);
        })
        .await?;

    tx.schema()
        .create("ticket_session_check_ins", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.foreign_id("event_session_id").constrained().cascade_on_delete();
            table.foreign_id("ticket_id").constrained().cascade_on_delete();
            table.timestamp("checked_in_at");
            table.timestamps();

            table.unique(["event_session_id", "ticket_id"]);
            table.index(["event_id", "event_session_id"]);
            table.index(["ticket_id"]);
        })
        .await?;

    tx.schema()
        .alter("check_in_audits", |table| {
            table
                .foreign_id("event_session_id")
                .nullable()
                .references("event_sessions")
                .null_on_delete();
            table.string("session_name").length(120).nullable();

            table.index(["event_session_id", "occurred_at"]);
        })
        .await
}
