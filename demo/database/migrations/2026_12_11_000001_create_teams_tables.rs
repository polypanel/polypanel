use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("teams", |table| {
            table.id();
            table.string("name");
            table.string("slug").unique();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("team_user", |table| {
            table.big_integer("team_id").index();
            table.big_integer("user_id").index();
        })
        .await?;
    tx.schema()
        .create("tasks", |table| {
            table.id();
            table.big_integer("team_id").index();
            table.string("title");
            table.string("status").default("todo");
            table.date("due_on").nullable();
            table.timestamps();
        })
        .await
}
