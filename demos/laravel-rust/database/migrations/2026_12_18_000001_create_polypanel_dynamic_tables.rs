use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("polypanel_schemas", |table| {
            table.id();
            table.string("schema_key").index();
            table.integer("schema_version").default(1);
            table.string("tenant_id").nullable().index();
            table.string("schema_hash").index();
            table.string("source").default("code").index();
            table.string("status").default("published").index();
            table.text("schema_json");
            table.timestamps();
            table.index(["schema_key", "tenant_id", "schema_version"]);
        })
        .await?;

    tx.schema()
        .create("dynamic_records", |table| {
            table.id();
            table.string("schema_key").index();
            table.integer("schema_version").default(1);
            table.string("tenant_id").nullable().index();
            table.string("context").nullable().index();
            table.text("payload");
            table.text("meta").nullable();
            table.timestamp("deleted_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("dynamic_record_indexes", |table| {
            table.id();
            table.big_integer("record_id").index();
            table.string("schema_key").index();
            table.string("field_path").index();
            table.string("val_string").nullable().index();
            table.double("val_number").nullable().index();
            table.string("val_date").nullable().index();
        })
        .await?;

    tx.schema()
        .create("dynamic_record_revisions", |table| {
            table.id();
            table.big_integer("record_id").index();
            table.string("schema_key").index();
            table.integer("schema_version").default(1);
            table.string("tenant_id").nullable().index();
            table.string("action").index();
            table.string("actor_id").nullable().index();
            table.string("actor_name").nullable();
            table.text("before_payload").nullable();
            table.text("after_payload").nullable();
            table.text("changed_fields");
            table.timestamp("created_at").nullable();
            table.index(["schema_key", "record_id"]);
        })
        .await
}
