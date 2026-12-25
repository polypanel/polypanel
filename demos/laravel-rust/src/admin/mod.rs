mod addresses;
mod arabic;
pub(crate) mod categories;
mod collections;
mod coupons;
mod customers;
mod french;
pub(crate) mod products;
mod reports;

use laravel::db::col;
use polypanel::prelude::*;

use crate::plugins::store_tools::StoreToolsPlugin;

pub use addresses::AddressResource;
pub use arabic::TRANSLATIONS;
pub use categories::CategoryResource;
pub use collections::CollectionResource;
pub use coupons::CouponResource;
pub use customers::CustomerResource;
pub use products::ProductResource;
pub use reports::ReportsPage;

pub fn panel() -> Panel {
    Panel::make()
        .path("/admin")
        .brand_name("PolyPanel Store")
        .brand_logo("/images/logo.svg")
        .dark_mode_brand_logo("/images/logo-dark.svg")
        .favicon("/favicon.svg")
        .sidebar_collapsible_on_desktop()
        .primary_color("amber")
        .login::<crate::models::User>()
        .registration()
        .password_reset()
        .email_verification()
        .multi_factor_authentication()
        // Or codes sent by email, turned on from the profile page.
        .email_authentication()
        // Saving is safer: a failing hook undoes the whole save, forms warn before unsaved
        // changes are lost, and a new email address waits for a link sent to it.
        .database_transactions()
        .dynamic_modules(true)
        .unsaved_changes_alerts()
        .email_change_verification()
        .database_notifications()
        // New notifications arrive as they are saved, over a server-sent event stream.
        .broadcast_notifications()
        .locales(["en", "ar", "fr", "es"])
        .translations("ar", arabic::TRANSLATIONS.iter().copied())
        .translations("fr", french::TRANSLATIONS.iter().copied())
        .resource(ProductResource)
        .resource(CategoryResource)
        .resource(CollectionResource)
        .resource(CouponResource)
        .resource(CustomerResource)
        .resource(AddressResource)
        .page(ReportsPage)
        // Categories and collections share one navigation item, with a sub-navigation of their
        // own, under `/admin/catalog`.
        .cluster(
            Cluster::make("catalog")
                .icon("squares-2x2")
                .navigation_group("Shop")
                .navigation_sort(2),
        )
        // In the user menu: the reports page, and PolyPanel's documentation in a new tab.
        .user_menu_item(UserMenuItem::make("Reports", "reports").icon("chart-bar"))
        .user_menu_item(
            UserMenuItem::make("Documentation", "https://github.com/polypanel/polypanel/tree/main/docs")
                .icon("document-text")
                .open_in_new_tab()
                .sort(10),
        )
        .navigation_item(
            NavigationItem::make("Storefront", "/")
                .icon("globe-alt")
                .group("Insights")
                .sort(10)
                .open_in_new_tab(),
        )
        .navigation_item(
            NavigationItem::make("Support panel", "/support")
                .icon("lifebuoy")
                .group("Insights")
                .sort(11),
        )
        .navigation_groups(["Shop", "Insights"])
        // Above the widgets: a date range and a status, which the widgets below narrow by.
        .dashboard_filters([
            DatePicker::make("from").label("Created from"),
            DatePicker::make("until").label("Created until"),
            Select::make("status")
                .label("Product status")
                .options(products::STATUSES),
        ])
        .widgets([
            Stat::count("Products", "products")
                .icon("shopping-bag")
                .description("In the catalog")
                .filtered(product_filters),
            Stat::count("Published", "products")
                .filter(col("status").eq("published"))
                .color("success")
                .icon("check-circle")
                .filtered(created_between),
            Stat::sum("Units in stock", "products", "stock")
                .color("info")
                .icon("archive-box")
                .filtered(product_filters),
            // Refreshes every 10 seconds, for sign-ups as they come.
            Stat::count("Customers", "customers")
                .filter(col("deleted_at").is_null())
                .color("warning")
                .icon("users")
                .filtered(created_between)
                .polling(10),
        ])
        .widget(
            Chart::line("New customers", "customers")
                .description("Sign-ups over the last two weeks")
                .per_day("created_at", 14)
                .filtered(created_between),
        )
        .widget(
            Chart::doughnut("Products by status", "products")
                .group_by("status")
                .labels([("draft", "Draft"), ("published", "Published"), ("archived", "Archived")])
                .filtered(created_between),
        )
        .widget(
            Chart::bar("Stock by category", "products")
                .group_by("category_id")
                .relationship("categories", "name")
                .sum("stock")
                .color("info")
                .column_span_full()
                .filtered(product_filters),
        )
        .widget(
            TableWidget::make("Latest products", "products")
                .columns([
                    TextColumn::make("name"),
                    TextColumn::make("category.name").label("Category"),
                    TextColumn::make("price").money("USD"),
                    TextColumn::make("status").badge(),
                ])
                .sort("created_at", true)
                .limit(5)
                .column_span_half()
                .filtered(product_filters),
        )
        // After the widgets, so the plugin's widget comes last, beside the table.
        .plugin(
            StoreToolsPlugin::make()
                .announcement("Free shipping on every order this week.")
                .publishing_goal(10),
        )
        // Four more chart types, after the plugin's widget so the dashboard's first widgets keep
        // their places.
        .widget(
            Chart::radar("Average rating by category", "products")
                .group_by("category_id")
                .relationship("categories", "name")
                .avg("rating")
                .filtered(product_filters),
        )
        .widget(
            // Refreshes every half minute, as customers sign up.
            Chart::polar_area("Customers by country", "customers")
                .group_by("country")
                .labels(customers::COUNTRIES)
                .filter(col("deleted_at").is_null())
                .filtered(created_between)
                .polling(30),
        )
        .widget(
            Chart::scatter("Price and stock", "products")
                .points("price", "stock")
                .point_label("name")
                .axis_labels("Price", "Stock")
                .filtered(product_filters),
        )
        .widget(
            Chart::bubble("Price, stock, and rating", "products")
                .description("Bigger bubbles are better rated")
                .points("price", "stock")
                .radius("rating")
                .point_label("name")
                .axis_labels("Price", "Stock")
                .color("success")
                .filtered(product_filters),
        )
        .build()
}

/// A name as a SKU part: "Red Velvet" → "RED-VELVET".
pub(crate) fn sku_part(name: &str) -> String {
    name.to_uppercase()
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// The dashboard's date range, on a table's `created_at`. "Until" takes the whole day.
fn created_between(filters: &FilterData) -> Vec<laravel::db::Condition> {
    let mut conditions = Vec::new();
    if let Some(from) = filters.str("from") {
        conditions.push(filters.column("created_at").ge(from.to_owned()));
    }
    if let Some(until) = filters.str("until") {
        conditions.push(filters.column("created_at").le(format!("{until}T23:59:59.999999")));
    }
    conditions
}

/// The date range, and the product status, for widgets on products.
fn product_filters(filters: &FilterData) -> Vec<laravel::db::Condition> {
    let mut conditions = created_between(filters);
    if let Some(status) = filters.str("status") {
        conditions.push(filters.column("status").eq(status.to_owned()));
    }
    conditions
}
