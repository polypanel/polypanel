use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("coupons", |table| {
            table.id();
            table.string("code").unique();
            table.integer("discount").default(10);
            table.date("expires_on").nullable();
            table.boolean("is_active").default(true);
            table.timestamps();
        })
        .await
}
