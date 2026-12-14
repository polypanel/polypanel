use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("exports", |table| {
            table.id();
            table.big_integer("user_id").nullable();
            table.string("resource");
            table.text("query");
            table.string("file_name").nullable();
            table.string("file_path").nullable();
            table.integer("total_rows");
            table.integer("processed_rows").default(0);
            table.timestamp("completed_at").nullable();
            table.timestamps();
        })
        .await
}
