use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // A customer's addresses: a resource nested under each customer.
    tx.schema()
        .create("addresses", |table| {
            table.id();
            table.foreign_id("customer_id").constrained().cascade_on_delete();
            table.string("label");
            table.string("line");
            table.string("city");
            table.string("country").nullable();
            table.boolean("is_default").default(false);
            table.timestamps();
        })
        .await?;
    // Staff notes on a customer, on a page of their own.
    tx.schema()
        .create("customer_notes", |table| {
            table.id();
            table.foreign_id("customer_id").constrained().cascade_on_delete();
            table.text("body");
            table.timestamps();
        })
        .await
}
