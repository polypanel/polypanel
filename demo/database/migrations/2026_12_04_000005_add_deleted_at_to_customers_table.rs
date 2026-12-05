use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("customers", |table| {
            table.timestamp("deleted_at").nullable().index();
        })
        .await
}
