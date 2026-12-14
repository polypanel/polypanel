//! Radar, polar area, scatter, and bubble charts on the dashboard, with its filters and polling.

use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn admin() -> User {
    create!(User::factory() { email: "admin@example.com" }).await.unwrap()
}

const RADAR: usize = 9;
const POLAR: usize = 10;
const SCATTER: usize = 11;
const BUBBLE: usize = 12;

async fn widgets(app: &Application, admin: &User, query: &str) -> Vec<Value> {
    let page = app.get(format!("/admin{query}")).acting_as(admin).await;
    page.assert_inertia()
        .prop("widgets")
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

/// A chart's labels and values, side by side.
fn pairs(chart: &Value) -> Vec<(String, f64)> {
    chart["labels"]
        .as_array()
        .unwrap()
        .iter()
        .zip(chart["data"].as_array().unwrap())
        .map(|(label, value)| (label.as_str().unwrap().to_owned(), value.as_f64().unwrap()))
        .collect()
}

/// A scatter or bubble chart's points' labels, in name order.
fn named(chart: &Value) -> Vec<String> {
    let mut names: Vec<String> = chart["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|point| point["label"].as_str().unwrap().to_owned())
        .collect();
    names.sort();
    names
}

#[laravel::test]
async fn radar_and_polar_area_charts_show_a_value_per_group(app: Application) {
    let admin = admin().await;
    let widgets = widgets(&app, &admin, "").await;

    let radar = &widgets[RADAR];
    assert_eq!(radar["type"], "chart");
    assert_eq!(radar["chartType"], "radar");
    assert_eq!(radar["heading"], "Average rating by category");
    // Keyboards average their one rating: an unrated product is left out of an average.
    let ratings = pairs(radar);
    assert!(ratings.contains(&("Keyboards".to_owned(), 5.0)), "{ratings:?}");
    assert!(ratings.contains(&("Mice".to_owned(), 3.5)), "{ratings:?}");
    assert!(ratings.contains(&("Monitors".to_owned(), 4.0)), "{ratings:?}");

    let polar = &widgets[POLAR];
    assert_eq!(polar["chartType"], "polar_area");
    assert_eq!(polar["polling"], 30);
    let countries = pairs(polar);
    // Groups follow the labels' order, with their names.
    assert_eq!(countries[0].0, "Egypt");
    let customers = laravel::db::table("customers")
        .filter(laravel::db::col("deleted_at").is_null())
        .count()
        .await
        .unwrap();
    assert_eq!(countries.iter().map(|(_, count)| count).sum::<f64>() as u64, customers);
}

#[laravel::test]
async fn scatter_and_bubble_charts_show_a_point_per_row(app: Application) {
    let admin = admin().await;
    let widgets = widgets(&app, &admin, "").await;

    let scatter = &widgets[SCATTER];
    assert_eq!(scatter["chartType"], "scatter");
    assert_eq!(scatter["axes"], json!({ "x": "Price", "y": "Stock" }));
    assert_eq!(scatter["points"].as_array().unwrap().len(), 5);
    let monitor = scatter["points"]
        .as_array()
        .unwrap()
        .iter()
        .find(|point| point["label"] == "4K Monitor")
        .unwrap();
    assert_eq!(monitor["x"], 399.99);
    assert_eq!(monitor["y"], 8.0);
    assert!(monitor.get("r").is_none());

    let bubble = &widgets[BUBBLE];
    assert_eq!(bubble["chartType"], "bubble");
    assert_eq!(bubble["color"], "success");
    let keyboard = bubble["points"]
        .as_array()
        .unwrap()
        .iter()
        .find(|point| point["label"] == "Mechanical Keyboard")
        .unwrap();
    assert_eq!(keyboard["r"], 5.0);
}

#[laravel::test]
async fn the_new_charts_follow_the_dashboards_filters_and_poll(app: Application) {
    let admin = admin().await;
    let widgets = widgets(&app, &admin, "?filters[status]=published").await;
    assert_eq!(
        named(&widgets[SCATTER]),
        ["Gaming Mouse", "Mechanical Keyboard", "Wireless Mouse"]
    );
    assert_eq!(named(&widgets[BUBBLE]).len(), 3);
    // Only mice and keyboards are published.
    let radar = pairs(&widgets[RADAR]);
    assert!(!radar.iter().any(|(label, _)| label == "Monitors"), "{radar:?}");

    // A polled chart reloads on its own, with the filters.
    let body: Value = app
        .get(format!("/admin/widgets/{POLAR}"))
        .acting_as(&admin)
        .await
        .json();
    assert_eq!(body["chartType"], "polar_area");
    assert_eq!(body["polling"], 30);
    let body: Value = app
        .get(format!("/admin/widgets/{SCATTER}?filters[status]=draft"))
        .acting_as(&admin)
        .await
        .json();
    assert_eq!(named(&body), ["4K Monitor"]);
}
