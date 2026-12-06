//! The query builder filter: rules on the table's columns, joined with "and" inside a group and
//! "or" between groups, each turned into a condition with bound values.

use laravel::db::{Condition, Expr};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::forms::{SelectOption, options};
use crate::relationships::OptionsSource;
use crate::tables::{Filter, FilterKind, is_date};

/// The kind of value a [`Constraint`] compares, which decides its operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConstraintKind {
    Text,
    Number,
    Date,
    Boolean,
    Select,
}

impl ConstraintKind {
    /// The operators a rule on this kind of constraint may use.
    pub(crate) fn operators(self) -> &'static [&'static str] {
        match self {
            Self::Text => &[
                "contains",
                "not_contains",
                "starts_with",
                "ends_with",
                "equals",
                "not_equals",
                "is_filled",
                "is_blank",
            ],
            Self::Number => &["eq", "ne", "gt", "gte", "lt", "lte", "is_filled", "is_blank"],
            Self::Date => &["on", "before", "after", "is_filled", "is_blank"],
            Self::Boolean => &["is_true", "is_false"],
            Self::Select => &["is", "is_not", "is_filled", "is_blank"],
        }
    }
}

/// One column users can write rules about in a [`QueryBuilder`] filter. Make one with
/// [`TextConstraint`], [`NumberConstraint`], [`DateConstraint`], [`BooleanConstraint`],
/// [`SelectConstraint`], or [`RelationshipConstraint`].
#[derive(Clone, Debug, Serialize)]
pub struct Constraint {
    pub(crate) name: String,
    #[serde(skip)]
    column: String,
    label: Option<String>,
    kind: ConstraintKind,
    operators: &'static [&'static str],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) options: Vec<SelectOption>,
    #[serde(skip)]
    pub(crate) relationship: Option<OptionsSource>,
}

impl Constraint {
    fn new(name: impl Into<String>, kind: ConstraintKind) -> Self {
        let name = name.into();
        Self {
            column: name.clone(),
            name,
            label: None,
            kind,
            operators: kind.operators(),
            options: Vec::new(),
            relationship: None,
        }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Compare another column than the constraint's name: the resource's own, or a related one
    /// such as `category.name`.
    #[must_use]
    pub fn column(mut self, column: impl Into<String>) -> Self {
        self.column = column.into();
        self
    }

    /// The options of a [`SelectConstraint`], as `[("draft", "Draft")]`.
    #[must_use]
    pub fn options<V: Into<String>, L: Into<String>>(mut self, list: impl IntoIterator<Item = (V, L)>) -> Self {
        self.options = options(list);
        self
    }

    /// The label as it shows, before translation.
    pub(crate) fn resolved_label(&self) -> String {
        self.label.clone().unwrap_or_else(|| crate::headline(&self.name))
    }

    /// The condition a rule makes, or `None` for a rule that doesn't fit the constraint: an
    /// unknown operator, or a value of the wrong shape. Values are always bound, never written
    /// into the SQL.
    fn condition(&self, column: Expr, operator: &str, value: &Value) -> Option<Condition> {
        if !self.operators.contains(&operator) {
            return None;
        }
        let text = match value {
            Value::String(text) => Some(text.trim().to_owned()).filter(|text| !text.is_empty()),
            Value::Number(number) => Some(number.to_string()),
            Value::Bool(flag) => Some(flag.to_string()),
            _ => None,
        };
        let condition = match (self.kind, operator) {
            (_, "is_filled") => match self.kind {
                ConstraintKind::Text => column.clone().is_not_null() & column.ne(""),
                _ => column.is_not_null(),
            },
            (_, "is_blank") => match self.kind {
                ConstraintKind::Text => column.clone().is_null() | column.eq(""),
                _ => column.is_null(),
            },
            (ConstraintKind::Text, operator) => {
                let text = text?;
                match operator {
                    "contains" => column.contains(text),
                    "not_contains" => !column.clone().contains(text) | column.is_null(),
                    "starts_with" => column.starts_with(text),
                    "ends_with" => column.ends_with(text),
                    "equals" => column.eq(text),
                    "not_equals" => column.clone().ne(text) | column.is_null(),
                    _ => return None,
                }
            }
            (ConstraintKind::Number, operator) => {
                let number: f64 = text?.parse().ok().filter(|number: &f64| number.is_finite())?;
                match operator {
                    "eq" => column.eq(number),
                    "ne" => column.ne(number),
                    "gt" => column.gt(number),
                    "gte" => column.ge(number),
                    "lt" => column.lt(number),
                    "lte" => column.le(number),
                    _ => return None,
                }
            }
            (ConstraintKind::Date, operator) => {
                let day = text.filter(|text| is_date(text))?;
                match operator {
                    // The whole day, for date-time columns too.
                    "on" => column.clone().ge(day.clone()) & column.le(format!("{day} 23:59:59")),
                    "before" => column.lt(day),
                    "after" => column.gt(format!("{day} 23:59:59")),
                    _ => return None,
                }
            }
            (ConstraintKind::Boolean, "is_true") => column.eq(true),
            (ConstraintKind::Boolean, "is_false") => column.clone().eq(false) | column.is_null(),
            (ConstraintKind::Select, operator) => {
                let values: Vec<String> = match value {
                    Value::Array(items) => items
                        .iter()
                        .filter_map(|item| match item {
                            Value::String(text) => Some(text.clone()),
                            Value::Number(number) => Some(number.to_string()),
                            _ => None,
                        })
                        .collect(),
                    _ => text.into_iter().collect(),
                };
                if values.is_empty() {
                    return None;
                }
                let keys: Vec<laravel::db::Value<'static>> = values
                    .iter()
                    .map(|value| match &self.relationship {
                        Some(source) if source.numeric_keys => crate::record::key_from_str(value),
                        _ => laravel::db::Value::Text(Some(value.clone().into())),
                    })
                    .collect();
                match operator {
                    "is" => column.is_in(keys),
                    "is_not" => column.clone().is_not_in(keys) | column.is_null(),
                    _ => return None,
                }
            }
            _ => return None,
        };
        Some(condition)
    }
}

/// A column of text: contains, starts or ends with, equals, filled, or blank.
pub struct TextConstraint;

impl TextConstraint {
    pub fn make(name: impl Into<String>) -> Constraint {
        Constraint::new(name, ConstraintKind::Text)
    }
}

/// A column of numbers: equal to, more or less than, filled, or blank.
pub struct NumberConstraint;

impl NumberConstraint {
    pub fn make(name: impl Into<String>) -> Constraint {
        Constraint::new(name, ConstraintKind::Number)
    }
}

/// A date or date-time column: on, before, or after a day, filled, or blank.
pub struct DateConstraint;

impl DateConstraint {
    pub fn make(name: impl Into<String>) -> Constraint {
        Constraint::new(name, ConstraintKind::Date)
    }
}

/// A boolean column: true or false.
pub struct BooleanConstraint;

impl BooleanConstraint {
    pub fn make(name: impl Into<String>) -> Constraint {
        Constraint::new(name, ConstraintKind::Boolean)
    }
}

/// A column holding one of [`options`](Constraint::options): is or isn't any of the picked ones.
pub struct SelectConstraint;

impl SelectConstraint {
    pub fn make(name: impl Into<String>) -> Constraint {
        Constraint::new(name, ConstraintKind::Select)
    }
}

/// A foreign key: is or isn't any of the picked rows of the related table, as
/// `RelationshipConstraint::make("category_id", "categories", "name")`.
pub struct RelationshipConstraint;

impl RelationshipConstraint {
    pub fn make(name: impl Into<String>, table: impl Into<String>, title: impl Into<String>) -> Constraint {
        let mut constraint = Constraint::new(name, ConstraintKind::Select);
        constraint.relationship = Some(OptionsSource::new(table, title));
        constraint
    }
}

/// A filter where users write their own rules, as "price is more than 100 and status is
/// published, or stock is 0". Rules in a group must all match; a row shows when any group
/// matches.
///
/// ```ignore
/// QueryBuilder::make("rules").constraints([
///     TextConstraint::make("name"),
///     NumberConstraint::make("price"),
///     SelectConstraint::make("status").options(STATUSES),
///     RelationshipConstraint::make("category_id", "categories", "name").label("Category"),
/// ])
/// ```
///
/// The rules travel in the URL as JSON in `filters[rules]`: a list of groups, each a list of
/// `{ "constraint", "operator", "value" }`.
pub struct QueryBuilder;

impl QueryBuilder {
    pub fn make(name: impl Into<String>) -> Filter {
        Filter::query_builder(name)
    }
}

/// One rule, as the browser sends it.
#[derive(Debug, Deserialize)]
pub(crate) struct Rule {
    pub constraint: String,
    pub operator: String,
    #[serde(default)]
    pub value: Value,
}

/// The groups of rules in a query builder filter's value; anything that isn't a list of lists
/// of rules counts as none.
pub(crate) fn parse(value: &str) -> Vec<Vec<Rule>> {
    let groups: Vec<Vec<Value>> = serde_json::from_str(value).unwrap_or_default();
    groups
        .into_iter()
        .map(|group| {
            group
                .into_iter()
                .filter_map(|rule| serde_json::from_value(rule).ok())
                .collect::<Vec<Rule>>()
        })
        .filter(|group| !group.is_empty())
        .collect()
}

/// The condition of a query builder filter's value: each group's rules joined with "and", the
/// groups with "or". Rules that don't fit their constraint are left out.
pub(crate) fn condition(filter: &Filter, value: &str, column: &mut dyn FnMut(&str) -> Expr) -> Option<Condition> {
    let FilterKind::QueryBuilder { constraints } = &filter.kind else {
        return None;
    };
    parse(value)
        .iter()
        .filter_map(|group| {
            group
                .iter()
                .filter_map(|rule| {
                    let constraint = constraints
                        .iter()
                        .find(|constraint| constraint.name == rule.constraint)?;
                    constraint.condition(column(&constraint.column), &rule.operator, &rule.value)
                })
                .reduce(|left, right| left & right)
        })
        .reduce(|left, right| left | right)
}

/// How many rules of a query builder filter's value fit their constraints.
pub(crate) fn count(filter: &Filter, value: &str) -> usize {
    let FilterKind::QueryBuilder { constraints } = &filter.kind else {
        return 0;
    };
    parse(value)
        .iter()
        .flatten()
        .filter(|rule| {
            constraints.iter().any(|constraint| {
                constraint.name == rule.constraint
                    && constraint
                        .condition(laravel::db::col("x"), &rule.operator, &rule.value)
                        .is_some()
            })
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_parse_from_groups_and_skip_what_isnt_a_rule() {
        let groups = parse(
            r#"[[{"constraint":"price","operator":"gt","value":"10"},{"nope":1}],[],[{"constraint":"name","operator":"contains","value":"x"}]]"#,
        );
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].len(), 1);
        assert!(parse("not json").is_empty());
        assert!(parse(r#"{"constraint":"price"}"#).is_empty());
    }

    #[test]
    fn rules_only_fit_their_constraint() {
        let price = NumberConstraint::make("price");
        let col = || laravel::db::col("price");
        assert!(price.condition(col(), "gt", &Value::from("10")).is_some());
        assert!(price.condition(col(), "gt", &Value::from("ten")).is_none());
        assert!(price.condition(col(), "contains", &Value::from("1")).is_none());
        let day = DateConstraint::make("published_at");
        assert!(day.condition(col(), "on", &Value::from("2026-12-01")).is_some());
        assert!(
            day.condition(col(), "on", &Value::from("2026-12-01' OR 1=1 --"))
                .is_none()
        );
        let status = SelectConstraint::make("status");
        assert!(status.condition(col(), "is", &serde_json::json!(["draft"])).is_some());
        assert!(status.condition(col(), "is", &serde_json::json!([])).is_none());
    }
}
