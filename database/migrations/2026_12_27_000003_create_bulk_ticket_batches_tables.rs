use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("bulk_batches", |table| {
            table.id();
            table.string("code").length(32).unique();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.foreign_id("ticket_tier_id").constrained().cascade_on_delete();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.string("company_name").length(160);
            table.string("contact_name").length(120);
            table.string("contact_email").length(160);
            table.string("billing_tax_id").length(80).nullable();
            table.text("billing_address").nullable();
            table.string("purchase_order_ref").length(80).nullable();
            table.text("notes").nullable();
            table.integer("quantity");
            table.integer("claimed_count").default(0);
            table.big_integer("unit_price_sen");
            table.big_integer("total_sen");
            table.string("status").length(24).default("invoiced");
            table.timestamp("due_at").nullable();
            table.timestamp("paid_at").nullable();
            table.string("claim_token").length(64).unique();
            table.boolean("claims_enabled").default(true);
            table.timestamps();

            table.unique(["order_id"]);
            table.index(["event_id", "status"]);
        })
        .await?;

    tx.schema()
        .alter("orders", |table| {
            table.boolean("is_bulk_invoice").default(false);
        })
        .await?;

    tx.schema()
        .alter("tickets", |table| {
            table
                .foreign_id("bulk_batch_id")
                .nullable()
                .references("bulk_batches")
                .null_on_delete();

            table.index(["bulk_batch_id", "attendee_email"]);
        })
        .await
}
