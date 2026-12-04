use laravel::db::{self, seeder, values};
use laravel::model::create;

use crate::models::User;

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    create!(User::factory() {
        name: "Test User",
        email: "test@example.com",
    })
    .await?;

    let now = laravel::now();

    for (name, slug) in [("Keyboards", "keyboards"), ("Mice", "mice"), ("Monitors", "monitors")] {
        db::table("categories")
            .insert(values! { name: name, slug: slug, is_visible: true, created_at: &now, updated_at: &now })
            .await?;
    }

    let products = [
        (
            "Mechanical Keyboard",
            "KB-001",
            "keyboards",
            129.0,
            42,
            "published",
            true,
        ),
        ("Wireless Mouse", "MS-002", "mice", 49.5, 120, "published", false),
        ("4K Monitor", "MN-003", "monitors", 399.99, 8, "draft", true),
        ("Ergonomic Keyboard", "KB-004", "keyboards", 89.0, 0, "archived", false),
        ("Gaming Mouse", "MS-005", "mice", 69.0, 64, "published", true),
    ];
    for (name, sku, category, price, stock, status, featured) in products {
        let category_id: Option<i64> = db::table("categories")
            .filter(db::col("slug").eq(category))
            .value("id")
            .await?;
        db::table("products")
            .insert(values! {
                category_id: category_id,
                name: name,
                sku: sku,
                price: price,
                stock: stock,
                status: status,
                is_featured: featured,
                created_at: &now,
                updated_at: &now,
            })
            .await?;
    }

    for (name, email, country) in [
        ("Ahmed Hassan", "ahmed@example.com", "EG"),
        ("Sara Ali", "sara@example.com", "AE"),
        ("John Smith", "john@example.com", "US"),
    ] {
        db::table("customers")
            .insert(values! { name: name, email: email, country: country, is_active: true, created_at: &now, updated_at: &now })
            .await?;
    }

    Ok(())
}
