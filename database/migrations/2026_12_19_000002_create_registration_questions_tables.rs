use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("event_questions", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.text("label");
            table.string("field_type").length(24);
            table.text("options_json").nullable();
            table.boolean("is_required").default(false);
            table.integer("sort_order").default(0);
            table.timestamps();

            table.index(["event_id", "sort_order"]);
        })
        .await?;

    tx.schema()
        .create("order_answers", |table| {
            table.id();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table
                .foreign_id("event_question_id")
                .nullable()
                .references("event_questions")
                .null_on_delete();
            table.text("question_label");
            table.text("answer_value");
            table.timestamps();

            table.index("order_id");
            table.index("event_question_id");
        })
        .await
}
