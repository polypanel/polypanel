use laravel::db::{self, col};
use polypanel::prelude::*;
use polypanel::record::Record;
use serde_json::{Map, Value, json};

/// A custom page with figures that no single resource shows.
pub struct ReportsPage;

impl CustomPage for ReportsPage {
    fn slug(&self) -> &str {
        "reports"
    }

    fn title(&self) -> String {
        "Reports".into()
    }

    fn component(&self) -> &str {
        "Admin/Reports"
    }

    fn navigation_icon(&self) -> &str {
        "chart-bar"
    }

    fn navigation_group(&self) -> Option<&str> {
        Some("Insights")
    }

    fn props<'a>(&'a self, _viewer: &'a Viewer) -> PropsFuture<'a> {
        Box::pin(async move {
            let products = db::table("products")
                .select(["name", "price", "stock"])
                .get::<Record>()
                .await?;
            let number = |row: &Record, key: &str| {
                row.0
                    .get(key)
                    .and_then(|value| {
                        value
                            .as_f64()
                            .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
                    })
                    .unwrap_or(0.0)
            };
            let mut inventory: Vec<Value> = products
                .iter()
                .map(|row| {
                    json!({
                        "name": row.0.get("name"),
                        "value": number(row, "price") * number(row, "stock"),
                    })
                })
                .collect();
            inventory.sort_by(|left, right| {
                right["value"]
                    .as_f64()
                    .partial_cmp(&left["value"].as_f64())
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let total: f64 = inventory.iter().filter_map(|row| row["value"].as_f64()).sum();

            let customers = db::table("customers")
                .select(["country"])
                .filter(col("deleted_at").is_null())
                .get::<Record>()
                .await?;
            let mut countries: Vec<(String, u64)> = Vec::new();
            for row in &customers {
                let country = row.0.get("country").and_then(Value::as_str).unwrap_or("—").to_owned();
                match countries.iter_mut().find(|(name, _)| *name == country) {
                    Some((_, count)) => *count += 1,
                    None => countries.push((country, 1)),
                }
            }
            countries.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(&right.0)));

            let mut props = Map::new();
            props.insert("inventoryValue".into(), json!(total));
            props.insert("inventory".into(), json!(inventory));
            props.insert(
                "countries".into(),
                json!(
                    countries
                        .iter()
                        .map(|(country, count)| json!({ "country": country, "customers": count }))
                        .collect::<Vec<_>>()
                ),
            );
            Ok(props)
        })
    }
}
