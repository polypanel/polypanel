use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("imports", |table| {
            table.id();
            table.big_integer("user_id").nullable();
            table.string("resource");
            table.string("file_name");
            table.string("file_path");
            table.text("columns");
            table.integer("total_rows");
            table.integer("processed_rows").default(0);
            table.integer("successful_rows").default(0);
            table.timestamp("completed_at").nullable();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("failed_import_rows", |table| {
            table.id();
            table.big_integer("import_id").index();
            table.text("data");
            table.text("validation_error");
            table.timestamps();
        })
        .await
}
