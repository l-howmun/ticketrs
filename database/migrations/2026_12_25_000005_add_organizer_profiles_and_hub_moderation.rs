use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("organizer_handle").length(40).nullable().unique();
            table.text("organizer_bio").nullable();
            table.string("organizer_website").length(255).nullable();
            table.boolean("is_approved_organizer").default(true);
        })
        .await
}
