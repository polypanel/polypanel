use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("store_settings", |table| {
            table.id();
            table.boolean("is_open").default(true);
            table.timestamps();
        })
        .await
}
