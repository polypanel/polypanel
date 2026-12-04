//! Dashboard widgets.

use laravel::db::{Condition, col};
use serde_json::{Value, json};

use crate::record::Record;

#[derive(Clone, Debug)]
enum Aggregate {
    Count,
    Sum(String),
    Avg(String),
}

/// A stat card on the dashboard, computed from a table when the page loads.
#[derive(Clone, Debug)]
pub struct Stat {
    label: String,
    table: String,
    aggregate: Aggregate,
    condition: Option<Condition>,
    description: Option<String>,
    color: String,
    icon: Option<String>,
    prefix: Option<String>,
}

impl Stat {
    fn new(label: impl Into<String>, table: impl Into<String>, aggregate: Aggregate) -> Self {
        Self {
            label: label.into(),
            table: table.into(),
            aggregate,
            condition: None,
            description: None,
            color: "primary".into(),
            icon: None,
            prefix: None,
        }
    }

    /// The number of rows in `table`.
    pub fn count(label: impl Into<String>, table: impl Into<String>) -> Self {
        Self::new(label, table, Aggregate::Count)
    }

    pub fn sum(
        label: impl Into<String>,
        table: impl Into<String>,
        column: impl Into<String>,
    ) -> Self {
        Self::new(label, table, Aggregate::Sum(column.into()))
    }

    pub fn avg(
        label: impl Into<String>,
        table: impl Into<String>,
        column: impl Into<String>,
    ) -> Self {
        Self::new(label, table, Aggregate::Avg(column.into()))
    }

    /// Only aggregate rows matching `condition`, as in `.filter(col("is_active").eq(true))`.
    #[must_use]
    pub fn filter(mut self, condition: Condition) -> Self {
        self.condition = Some(condition);
        self
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// `primary`, `success`, `warning`, `danger`, `info`, or `gray`.
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = color.into();
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    #[must_use]
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }

    pub(crate) async fn resolve(&self) -> laravel::Result<Value> {
        let mut query = crate::record::table(&self.table);
        if let Some(condition) = &self.condition {
            query = query.filter(condition.clone());
        }
        let value = match &self.aggregate {
            Aggregate::Count => json!(query.count().await?),
            Aggregate::Sum(column) => {
                aggregate(query.select((col(column.clone()).sum().alias("aggregate"),))).await?
            }
            Aggregate::Avg(column) => {
                aggregate(query.select((col(column.clone()).avg().alias("aggregate"),))).await?
            }
        };
        Ok(json!({
            "label": self.label,
            "value": value,
            "description": self.description,
            "color": self.color,
            "icon": self.icon,
            "prefix": self.prefix,
        }))
    }
}

/// Read an aggregate whatever numeric type the database returns it as, such as an integer `SUM` on
/// SQLite or a `NUMERIC` one on PostgreSQL.
async fn aggregate(query: laravel::db::Builder) -> laravel::Result<Value> {
    let record = query.first::<Record>().await?.unwrap_or_default();
    let value = record.0.get("aggregate").cloned().unwrap_or(Value::Null);
    Ok(match value {
        Value::Null => json!(0),
        Value::String(text) => text
            .parse::<f64>()
            .map_or(Value::String(text), |number| json!(number)),
        other => other,
    })
}
