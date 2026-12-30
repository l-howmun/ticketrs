use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("event_members", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("role").length(24);
            table
                .foreign_id("invited_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table.unique(["event_id", "user_id"]);
            table.index(["user_id", "event_id"]);
        })
        .await
}
