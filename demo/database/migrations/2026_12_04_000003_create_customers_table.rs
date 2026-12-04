use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("customers", |table| {
            table.id();
            table.string("name");
            table.string("email").unique();
            table.string("phone").nullable();
            table.string("country").nullable();
            table.boolean("is_active").default(true);
            table.timestamps();
        })
        .await
}
