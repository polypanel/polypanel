use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_seo", |table| {
            table.id();
            table.foreign_id("product_id").unique().constrained().cascade_on_delete();
            table.string("url_handle").nullable().unique();
            table.string("meta_title").nullable();
            table.text("meta_description").nullable();
        })
        .await
}
