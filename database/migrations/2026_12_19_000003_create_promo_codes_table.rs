use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("promo_codes", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table
                .foreign_id("ticket_tier_id")
                .nullable()
                .references("ticket_tiers")
                .null_on_delete();
            table.string("code").length(40);
            table.string("discount_type").length(24);
            table.big_integer("discount_value");
            table.integer("max_redemptions").nullable();
            table.integer("redeemed_count").default(0);
            table.timestamp("expires_at").nullable();
            table.boolean("is_active").default(true);
            table.timestamps();

            table.unique(["event_id", "code"]);
            table.index(["event_id", "is_active"]);
            table.index("ticket_tier_id");
        })
        .await?;

    tx.schema()
        .alter("orders", |table| {
            table
                .foreign_id("promo_code_id")
                .nullable()
                .references("promo_codes")
                .null_on_delete();
            table.string("promo_code").length(40).nullable();
            table.big_integer("discount_sen").default(0);

            table.index("promo_code_id");
        })
        .await
}
