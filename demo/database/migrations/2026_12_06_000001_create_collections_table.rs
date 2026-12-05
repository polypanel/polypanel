use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("collections", |table| {
            table.id();
            table.string("name");
            table.string("slug").unique();
            table.text("description").nullable();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("collection_product", |table| {
            table.id();
            table.foreign_id("collection_id").constrained().cascade_on_delete();
            table.foreign_id("product_id").constrained().cascade_on_delete();
            table.unique(["collection_id", "product_id"]);
        })
        .await
}
