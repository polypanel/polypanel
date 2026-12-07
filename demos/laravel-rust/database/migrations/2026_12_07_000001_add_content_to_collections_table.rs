use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("collections", |table| {
            table.text("body").nullable();
            table.text("content").nullable();
        })
        .await
}
