use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("products", |table| {
            table.string("color").nullable();
            table.text("tags").nullable();
            table.text("channels").nullable();
            table.string("shipping").default("standard");
            table.boolean("requires_age_check").default(false);
            table.text("attributes").nullable();
            table.text("variants").nullable();
            table.text("notes").nullable();
        })
        .await
}
