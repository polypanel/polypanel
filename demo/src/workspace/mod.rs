//! A third panel, shared by teams: each team (a tenant) sees only its own tasks, at
//! `/workspace/{team}`.
//!
//! Users belong to teams through `team_user`, and tasks to teams through their `team_id`. PolyPanel
//! scopes every list, record page, widget, and export to the team in the URL, and gives new tasks
//! its key.

use polypanel::prelude::*;

use crate::models::User;

pub(crate) const STATUSES: [(&str, &str); 3] = [("todo", "To do"), ("doing", "In progress"), ("done", "Done")];

pub fn panel() -> Panel {
    Panel::make()
        .id("workspace")
        .path("/workspace")
        .brand_name("PolyPanel Workspace")
        // The navigation sits in the top bar instead of a sidebar.
        .top_navigation()
        .login::<User>()
        .plugin(crate::plugins::workspace_theme::WorkspaceThemePlugin)
        // Users create teams and edit the current one; a team can have its own domain, and a
        // team whose plan has expired is sent to billing.
        .tenant(
            Tenancy::make("teams")
                .label("Team")
                .registration()
                .profile()
                .domain_attribute("domain")
                .billing(Billing)
                .requires_subscription(),
        )
        .database_notifications()
        .locales(["en", "ar"])
        .translations("ar", crate::admin::TRANSLATIONS.iter().copied())
        .translations(
            "ar",
            [
                ("Team", "الفريق"),
                ("Task", "مهمة"),
                ("Tasks", "المهام"),
                ("Title", "العنوان"),
                ("Due on", "تاريخ الاستحقاق"),
                ("To do", "للتنفيذ"),
                ("In progress", "قيد التنفيذ"),
                ("Done", "منجزة"),
                ("Open tasks", "المهام المفتوحة"),
                ("Admin panel", "لوحة الإدارة"),
                ("Links", "روابط"),
            ],
        )
        .resource(TaskResource)
        .navigation_item(
            NavigationItem::make("Admin panel", "/admin")
                .icon("cog-6-tooth")
                .group("Links")
                .sort(10),
        )
        .widgets([
            Stat::count("Tasks", "tasks").icon("clipboard-document-list"),
            Stat::count("Open tasks", "tasks")
                .filter(laravel::db::col("status").ne("done"))
                .icon("clock")
                .color("warning"),
        ])
        .build()
}

/// Where teams pay: a team is subscribed until its plan expires.
struct Billing;

impl TenantBilling for Billing {
    fn is_subscribed<'a>(&'a self, tenant: &'a Tenant) -> SubscribedFuture<'a> {
        Box::pin(async move { Ok(tenant.record.get("plan").and_then(|plan| plan.as_str()) != Some("expired")) })
    }

    fn billing_url(&self, tenant: &Tenant) -> String {
        format!("https://billing.example.com/teams/{}", tenant.slug)
    }
}

/// A team's tasks.
pub struct TaskResource;

impl Resource for TaskResource {
    fn model_table(&self) -> &str {
        "tasks"
    }

    fn record_title_attribute(&self) -> Option<&str> {
        Some("title")
    }

    fn navigation_icon(&self) -> &str {
        "clipboard-document-list"
    }

    fn form(&self, form: Form) -> Form {
        form.columns(2).schema([
            TextInput::make("title").required().max_length(255).column_span_full(),
            Select::make("status").options(STATUSES).required().default("todo"),
            DatePicker::make("due_on").label("Due on"),
        ])
    }

    fn table(&self, table: Table) -> Table {
        table
            .columns([
                TextColumn::make("title").searchable().sortable(),
                TextColumn::make("status")
                    .colors([("todo", "gray"), ("doing", "warning"), ("done", "success")])
                    .sortable(),
                TextColumn::make("due_on").label("Due on").date().sortable(),
            ])
            .filters([SelectFilter::make("status").options(STATUSES)])
            .default_sort("due_on", false)
            // Teams with more than two tasks get their export by notification.
            .queue_exports_over(2)
    }
}
