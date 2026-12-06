use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Codes by email, as `polypanel:mfa-table` adds now.
    tx.schema()
        .alter("users", |table| {
            table.boolean("has_email_authentication").default(false);
        })
        .await?;
    // Each team's own domain, if it has one, and its plan, for billing.
    tx.schema()
        .alter("teams", |table| {
            table.string("domain").nullable().unique();
            table.string("plan").default("pro");
        })
        .await
}
