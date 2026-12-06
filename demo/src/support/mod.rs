//! A second panel, for the support team: customers only, at `/support`, in its own color.
//!
//! It shares the admin panel's users, so one login opens both, but only staff (with an
//! `@example.com` address) may use it. People who signed up on the storefront are turned away.
//! Staff must protect their account with an authenticator app before they use it.

use laravel::db::col;
use polypanel::prelude::*;

use crate::admin::CustomerResource;
use crate::models::User;

pub fn panel() -> Panel {
    Panel::make()
        .id("support")
        .path("/support")
        .brand_name("PolyPanel Support")
        .primary_color("sky")
        .login::<User>()
        .can_access(|viewer| {
            viewer
                .user::<User>()
                .is_some_and(|user| user.email.ends_with("@example.com"))
        })
        .require_multi_factor_authentication()
        .database_notifications()
        .locales(["en", "ar"])
        .translations("ar", crate::admin::TRANSLATIONS.iter().copied())
        .translations(
            "ar",
            [("Active customers", "العملاء النشطون"), ("Admin panel", "لوحة الإدارة")],
        )
        .resource(CustomerResource)
        .navigation_item(
            NavigationItem::make("Admin panel", "/admin")
                .icon("cog-6-tooth")
                .sort(10),
        )
        .widgets([
            Stat::count("Customers", "customers").icon("users"),
            Stat::count("Active customers", "customers")
                .filter(col("is_active").eq(true))
                .icon("check-circle")
                .color("success"),
        ])
        .build()
}
