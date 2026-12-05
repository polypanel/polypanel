use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("categories", |table| {
            table.integer("sort_order").default(0).index();
        })
        .await
}
