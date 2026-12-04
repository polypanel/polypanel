//! Relationships between a resource's table and other tables.

use laravel::db::col;

use crate::forms::SelectOption;
use crate::record::{self, Record};

/// A `belongs to` relationship: this table holds a foreign key to another table's row, as
/// `products.category_id` points at `categories.id`. Name it in [`Resource::relations`](crate::Resource::relations)
/// so table columns can read `category.name`.
#[derive(Clone, Debug)]
pub struct BelongsTo {
    pub(crate) name: String,
    pub(crate) table: String,
    pub(crate) foreign_key: String,
    pub(crate) owner_key: String,
}

impl BelongsTo {
    /// `BelongsTo::make("category", "categories")` joins `categories` on `category_id = categories.id`.
    pub fn make(name: impl Into<String>, table: impl Into<String>) -> Self {
        let name = name.into();
        Self {
            foreign_key: format!("{name}_id"),
            name,
            table: table.into(),
            owner_key: "id".into(),
        }
    }

    #[must_use]
    pub fn foreign_key(mut self, column: impl Into<String>) -> Self {
        self.foreign_key = column.into();
        self
    }

    #[must_use]
    pub fn owner_key(mut self, column: impl Into<String>) -> Self {
        self.owner_key = column.into();
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Where a select field or filter loads its options from: `title` labels each row of `table`, and
/// `key` is the value stored.
#[derive(Clone, Debug)]
pub struct OptionsSource {
    pub(crate) table: String,
    pub(crate) title: String,
    pub(crate) key: String,
    pub(crate) numeric_keys: bool,
}

impl OptionsSource {
    pub(crate) fn new(table: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            table: table.into(),
            title: title.into(),
            key: "id".into(),
            numeric_keys: true,
        }
    }

    pub(crate) async fn load(&self) -> laravel::Result<Vec<SelectOption>> {
        let rows = record::table(&self.table)
            .select([self.key.as_str(), self.title.as_str()])
            .order_by(col(self.title.clone()).asc())
            .limit(1000)
            .get::<Record>()
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| SelectOption {
                value: text(row.0.get(&self.key)),
                label: text(row.0.get(&self.title)),
            })
            .collect())
    }
}

fn text(value: Option<&serde_json::Value>) -> String {
    match value {
        Some(serde_json::Value::String(text)) => text.clone(),
        Some(serde_json::Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}
