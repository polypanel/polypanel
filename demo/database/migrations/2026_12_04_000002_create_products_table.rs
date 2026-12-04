use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("products", |table| {
            table.id();
            table.big_integer("category_id").nullable().index();
            table.string("name");
            table.string("sku").unique();
            table.text("description").nullable();
            table.double("price").default(0);
            table.integer("stock").default(0);
            table.string("status").default("draft");
            table.boolean("is_featured").default(false);
            table.date("published_at").nullable();
            table.timestamps();
        })
        .await
}
