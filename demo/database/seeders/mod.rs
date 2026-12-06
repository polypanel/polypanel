use laravel::db::{self, seeder, values};
use laravel::model::create;
use laravel::time::{Dates, ToSpan};

use polypanel::notifications::{Notification, NotificationAction};

use crate::models::User;

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let user = create!(User::factory() {
        name: "Test User",
        email: "test@example.com",
    })
    .await?;

    let now = laravel::now();

    // The workspace panel's teams: the test user is in both, Omar only in Dubai.
    let omar = create!(User::factory() {
        name: "Omar Saleh",
        email: "dubai@example.com",
    })
    .await?;
    // Each task: its title, status, and due date.
    type Tasks = &'static [(&'static str, &'static str, &'static str)];
    let tasks: [(&str, &str, Tasks); 2] = [
        (
            "Cairo Store",
            "cairo",
            &[
                ("Restock keyboards", "doing", "2026-12-20"),
                ("Photograph new monitors", "todo", "2026-12-24"),
                ("Reply to supplier", "done", "2026-12-15"),
            ],
        ),
        (
            "Dubai Store",
            "dubai",
            &[
                ("Plan the opening sale", "todo", "2027-01-05"),
                ("Hire a cashier", "doing", "2026-12-28"),
            ],
        ),
    ];
    for (name, slug, team_tasks) in tasks {
        let team = db::table("teams")
            .insert_get_id(
                values! { name: name, slug: slug, created_at: &now, updated_at: &now },
                "id",
            )
            .await?;
        let mut members = vec![user.id];
        if slug == "dubai" {
            members.push(omar.id);
        }
        for member in members {
            db::table("team_user")
                .insert(values! { team_id: team, user_id: member })
                .await?;
        }
        for (title, status, due_on) in team_tasks {
            db::table("tasks")
                .insert(values! { team_id: team, title: *title, status: *status, due_on: *due_on, created_at: &now, updated_at: &now })
                .await?;
        }
    }

    for (sort_order, name, slug) in [
        (1, "Keyboards", "keyboards"),
        (2, "Mice", "mice"),
        (3, "Monitors", "monitors"),
    ] {
        db::table("categories")
            .insert(values! { name: name, slug: slug, is_visible: true, sort_order: sort_order, created_at: &now, updated_at: &now })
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

    for (sku, published_at) in [
        ("KB-001", "2026-10-03"),
        ("MS-002", "2026-11-14"),
        ("MS-005", "2026-12-01"),
    ] {
        db::table("products")
            .filter(db::col("sku").eq(sku))
            .update(values! { published_at: published_at })
            .await?;
    }

    for (sku, rating) in [("KB-001", 5), ("MS-002", 4), ("MN-003", 4), ("MS-005", 3)] {
        db::table("products")
            .filter(db::col("sku").eq(sku))
            .update(values! { rating: rating })
            .await?;
    }

    // A keyboard's attributes, shown as a table and as JSON on its view page.
    db::table("products")
        .filter(db::col("sku").eq("KB-001"))
        .update(values! { attributes: r#"{"layout":"ANSI","switches":"Brown","backlight":"RGB"}"# })
        .await?;

    for (name, slug, skus) in [
        ("Best sellers", "best-sellers", &["KB-001", "MS-002"][..]),
        ("Gaming gear", "gaming-gear", &["KB-001", "MS-005", "MN-003"][..]),
        ("Clearance", "clearance", &["KB-004"][..]),
    ] {
        db::table("collections")
            .insert(values! { name: name, slug: slug, created_at: &now, updated_at: &now })
            .await?;
        let collection_id: Option<i64> = db::table("collections")
            .filter(db::col("slug").eq(slug))
            .value("id")
            .await?;
        for sku in skus {
            let product_id: Option<i64> = db::table("products")
                .filter(db::col("sku").eq(*sku))
                .value("id")
                .await?;
            db::table("collection_product")
                .insert(values! { collection_id: collection_id, product_id: product_id })
                .await?;
        }
    }

    // A page body for the best sellers, written with the rich editor and the builder.
    let content = serde_json::json!([
        { "type": "heading", "data": { "text": "This month's favourites", "level": "h2" } },
        { "type": "paragraph", "data": { "text": "<p>The products our customers <strong>keep coming back for</strong>.</p>" } },
        { "type": "call_to_action", "data": { "label": "Shop the collection", "url": "https://example.com/best-sellers" } },
    ]);
    db::table("collections")
        .filter(db::col("slug").eq("best-sellers"))
        .update(values! {
            body: "<p>Our <em>most loved</em> gear, picked from last month's orders.</p>",
            content: content.to_string(),
        })
        .await?;

    let keyboard: Option<i64> = db::table("products")
        .filter(db::col("sku").eq("KB-001"))
        .value("id")
        .await?;
    db::table("product_seo")
        .insert(values! {
            product_id: keyboard,
            url_handle: "mechanical-keyboard",
            meta_title: "Mechanical Keyboard: tactile switches, quiet build",
            meta_description: "A full-size mechanical keyboard with hot-swap switches.",
        })
        .await?;

    for (code, discount, expires_on, is_active) in [
        ("WELCOME10", 10, None, true),
        ("WINTER25", 25, Some("2026-12-31"), true),
        ("SUMMER15", 15, Some("2026-08-31"), false),
    ] {
        db::table("coupons")
            .insert(values! { code: code, discount: discount, expires_on: expires_on, is_active: is_active, created_at: &now, updated_at: &now })
            .await?;
    }

    // Customers who signed up over the last two weeks, for the dashboard's trend chart.
    for (name, email, country, days_ago) in [
        ("Ahmed Hassan", "ahmed@example.com", "EG", 12),
        ("Sara Ali", "sara@example.com", "AE", 9),
        ("John Smith", "john@example.com", "US", 9),
        ("Tarek Nabil", "tarek@example.com", "EG", 6),
        ("Youssef Adel", "youssef@example.com", "EG", 3),
        ("Zainab Omar", "zainab@example.com", "AE", 1),
        ("Zoe Miller", "zoe@example.com", "US", 0),
    ] {
        let joined = laravel::now().minus(days_ago.days());
        let customer = db::table("customers")
            .insert_get_id(
                values! { name: name, email: email, country: country, is_active: true, created_at: &joined, updated_at: &joined },
                "id",
            )
            .await?;
        // Ahmed's addresses and notes, under his record.
        if email == "ahmed@example.com" {
            for (label, line, city, is_default) in [
                ("Home", "12 Tahrir Street", "Cairo", true),
                ("Office", "5 Corniche Road", "Alexandria", false),
            ] {
                db::table("addresses")
                    .insert(values! { customer_id: customer, label: label, line: line, city: city, country: "EG", is_default: is_default, created_at: &now, updated_at: &now })
                    .await?;
            }
            for body in ["Prefers delivery after 5 pm.", "Asked about bulk prices for keyboards."] {
                db::table("customer_notes")
                    .insert(values! { customer_id: customer, body: body, created_at: &now, updated_at: &now })
                    .await?;
            }
        }
    }

    // A few notifications under the bell, the oldest already read.
    Notification::make()
        .title("Low stock")
        .body("Ergonomic Keyboard")
        .warning()
        .actions([NotificationAction::make("restock")
            .label("View product")
            .url("/admin/products?search=KB-004")])
        .send_to(user.id)
        .await?;
    db::table("notifications").update(values! { read_at: &now }).await?;
    Notification::make()
        .title("Weekly report is ready")
        .icon("chart-bar")
        .color("primary")
        .actions([NotificationAction::make("open")
            .label("Open reports")
            .url("/admin/reports")
            .button()])
        .send_to(user.id)
        .await?;
    Notification::make()
        .title("New customer")
        .body("Layla Hassan")
        .icon("user-plus")
        .color("info")
        .actions([NotificationAction::make("view")
            .label("View customer")
            .url("/admin/customers")
            .mark_as_read()])
        .send_to(user.id)
        .await?;

    Ok(())
}
