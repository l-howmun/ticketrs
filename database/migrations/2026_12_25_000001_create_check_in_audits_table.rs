use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("check_in_audits", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.foreign_id("ticket_id").constrained().cascade_on_delete();
            table
                .foreign_id("actor_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("action").length(32);
            table.string("actor_label").length(120);
            table.string("reason").length(255).nullable();
            table.timestamp("occurred_at");
            table.timestamps();

            table.index(["event_id", "occurred_at"]);
            table.index(["ticket_id", "occurred_at"]);
        })
        .await
}
