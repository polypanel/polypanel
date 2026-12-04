mod categories;
mod customers;
mod products;

use frs::prelude::*;
use laravel::db::col;

pub use categories::CategoryResource;
pub use customers::CustomerResource;
pub use products::ProductResource;

pub fn panel() -> Panel {
    Panel::make()
        .path("/admin")
        .brand_name("FRS Store")
        .primary_color("amber")
        .login::<crate::models::User>()
        .resource(ProductResource)
        .resource(CategoryResource)
        .resource(CustomerResource)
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
            Stat::count("Customers", "customers").color("warning").icon("users"),
        ])
        .build()
}
