use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("products", |table| {
            // Quantity discounts, edited as a table repeater: a JSON list of tiers.
            table.text("price_tiers").nullable();
        })
        .await
}
