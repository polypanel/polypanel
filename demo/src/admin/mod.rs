mod arabic;
pub(crate) mod categories;
mod collections;
mod coupons;
mod customers;
mod products;
mod reports;

use laravel::db::col;
use tram::prelude::*;

use crate::plugins::store_tools::StoreToolsPlugin;

pub use categories::CategoryResource;
pub use collections::CollectionResource;
pub use coupons::CouponResource;
pub use customers::CustomerResource;
pub use products::ProductResource;
pub use reports::ReportsPage;

pub fn panel() -> Panel {
    Panel::make()
        .path("/admin")
        .brand_name("Tram Store")
        .primary_color("amber")
        .login::<crate::models::User>()
        .registration()
        .password_reset()
        .email_verification()
        .database_notifications()
        .locales(["en", "ar"])
        .translations("ar", arabic::TRANSLATIONS.iter().copied())
        .resource(ProductResource)
        .resource(CategoryResource)
        .resource(CollectionResource)
        .resource(CouponResource)
        .resource(CustomerResource)
        .page(ReportsPage)
        .navigation_item(
            NavigationItem::make("Storefront", "/")
                .icon("globe-alt")
                .group("Insights")
                .sort(10)
                .open_in_new_tab(),
        )
        .navigation_groups(["Shop", "Insights"])
        .plugin(StoreToolsPlugin::make().announcement("Free shipping on every order this week."))
        .widgets([
            Stat::count("Products", "products")
                .icon("shopping-bag")
                .description("In the catalog"),
            Stat::count("Published", "products")
                .filter(col("status").eq("published"))
                .color("success")
                .icon("check-circle"),
            Stat::sum("Units in stock", "products", "stock")
                .color("info")
                .icon("archive-box"),
            Stat::count("Customers", "customers")
                .filter(col("deleted_at").is_null())
                .color("warning")
                .icon("users"),
        ])
        .widget(
            Chart::line("New customers", "customers")
                .description("Sign-ups over the last two weeks")
                .per_day("created_at", 14),
        )
        .widget(
            Chart::doughnut("Products by status", "products")
                .group_by("status")
                .labels([("draft", "Draft"), ("published", "Published"), ("archived", "Archived")]),
        )
        .widget(
            Chart::bar("Stock by category", "products")
                .group_by("category_id")
                .relationship("categories", "name")
                .sum("stock")
                .color("info")
                .column_span_full(),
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
                .limit(5),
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
