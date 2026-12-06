use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("coupons", |table| {
            // Where the code works: online, in store, or both.
            table.string("channel").nullable();
            // The days of the week it works on, as a JSON list.
            table.text("days").nullable();
            // Extra conditions for the checkout, as JSON.
            table.text("conditions").nullable();
            // The cashier's PIN for codes used in store.
            table.string("pin").nullable();
            // What the discount applies to: a product or a whole category.
            table.string("target_type").nullable();
            table.big_integer("target_id").nullable();
            // A product given away with the order.
            table.big_integer("gift_product_id").nullable();
            // Items bundled with the offer, as a JSON list of `{ item: { type, id }, quantity }`.
            table.text("bundle").nullable();
        })
        .await
}
