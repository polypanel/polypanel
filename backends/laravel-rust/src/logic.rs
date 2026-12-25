//! Safe, zero-eval declarative logic engine for PolyPanel dynamic modules.
//!
//! Parity with `@polypanel/core/src/logic.ts` and PHP `DeclarativeLogic`:
//! - `computed` Expression AST evaluation
//! - `workflows` state-machine transition actions & server-side enforcement
//! - `upcast` schema-evolution rules applied automatically on read

use serde_json::{Map, Number, Value, json};

pub const ALLOWED_EXPRESSION_OPS: &[&str] = &[
    "literal", "field", "add", "sub", "mul", "div", "round", "min", "max", "concat", "eq", "neq", "gt", "gte", "lt",
    "lte", "and", "or", "not", "if", "coalesce",
];

const MAX_DEPTH: usize = 32;

/// Declarative logic evaluator for dynamic modules.
pub struct DeclarativeLogic;

impl DeclarativeLogic {
    /// Safely evaluate a declarative Expression AST node against `data`.
    pub fn evaluate_expression(node: &Value, data: &Map<String, Value>) -> Value {
        Self::eval_node(node, data, 0)
    }

    fn eval_node(node: &Value, data: &Map<String, Value>, depth: usize) -> Value {
        if depth > MAX_DEPTH {
            return Value::Null;
        }
        let Some(obj) = node.as_object() else {
            return Value::Null;
        };
        let op = obj.get("op").and_then(Value::as_str).unwrap_or("");
        let args = obj.get("args").and_then(Value::as_array);
        let eval_arg = |idx: usize| -> Value {
            args.and_then(|list| list.get(idx))
                .map(|child| Self::eval_node(child, data, depth + 1))
                .unwrap_or(Value::Null)
        };

        match op {
            "literal" => obj.get("value").cloned().unwrap_or(Value::Null),
            "field" => obj
                .get("name")
                .and_then(Value::as_str)
                .and_then(|name| data.get(name))
                .cloned()
                .unwrap_or(Value::Null),
            "add" => {
                let sum: f64 = args
                    .map(|list| {
                        list.iter()
                            .map(|c| Self::to_number(&Self::eval_node(c, data, depth + 1)))
                            .sum()
                    })
                    .unwrap_or(0.0);
                Self::num_value(sum)
            }
            "sub" => {
                let Some(list) = args else {
                    return Self::num_value(0.0);
                };
                if list.is_empty() {
                    return Self::num_value(0.0);
                }
                let first = Self::to_number(&Self::eval_node(&list[0], data, depth + 1));
                if list.len() == 1 {
                    return Self::num_value(-first);
                }
                let result = list[1..].iter().fold(first, |acc, c| {
                    acc - Self::to_number(&Self::eval_node(c, data, depth + 1))
                });
                Self::num_value(result)
            }
            "mul" => {
                let Some(list) = args else {
                    return Self::num_value(0.0);
                };
                if list.is_empty() {
                    return Self::num_value(0.0);
                }
                let result = list.iter().fold(1.0, |acc, c| {
                    acc * Self::to_number(&Self::eval_node(c, data, depth + 1))
                });
                Self::num_value(result)
            }
            "div" => {
                let Some(list) = args else {
                    return Self::num_value(0.0);
                };
                if list.len() < 2 {
                    return Self::num_value(0.0);
                }
                let mut acc = Self::to_number(&Self::eval_node(&list[0], data, depth + 1));
                for c in &list[1..] {
                    let divisor = Self::to_number(&Self::eval_node(c, data, depth + 1));
                    if divisor == 0.0 {
                        return Self::num_value(0.0);
                    }
                    acc /= divisor;
                }
                Self::num_value(acc)
            }
            "round" => {
                let val = Self::to_number(&eval_arg(0));
                let precision = obj.get("precision").and_then(Value::as_i64).unwrap_or(2).clamp(0, 10) as i32;
                let factor = 10_f64.powi(precision);
                Self::num_value((val * factor).round() / factor)
            }
            "min" => {
                let Some(list) = args else {
                    return Self::num_value(0.0);
                };
                let min_val = list
                    .iter()
                    .map(|c| Self::to_number(&Self::eval_node(c, data, depth + 1)))
                    .reduce(f64::min)
                    .unwrap_or(0.0);
                Self::num_value(min_val)
            }
            "max" => {
                let Some(list) = args else {
                    return Self::num_value(0.0);
                };
                let max_val = list
                    .iter()
                    .map(|c| Self::to_number(&Self::eval_node(c, data, depth + 1)))
                    .reduce(f64::max)
                    .unwrap_or(0.0);
                Self::num_value(max_val)
            }
            "concat" => {
                let sep = obj.get("separator").and_then(Value::as_str).unwrap_or("");
                let parts: Vec<String> = args
                    .map(|list| {
                        list.iter()
                            .map(|c| Self::to_text(&Self::eval_node(c, data, depth + 1)))
                            .collect()
                    })
                    .unwrap_or_default();
                Value::String(parts.join(sep))
            }
            "eq" => Value::Bool(Self::to_text(&eval_arg(0)) == Self::to_text(&eval_arg(1))),
            "neq" => Value::Bool(Self::to_text(&eval_arg(0)) != Self::to_text(&eval_arg(1))),
            "gt" => Value::Bool(Self::to_number(&eval_arg(0)) > Self::to_number(&eval_arg(1))),
            "gte" => Value::Bool(Self::to_number(&eval_arg(0)) >= Self::to_number(&eval_arg(1))),
            "lt" => Value::Bool(Self::to_number(&eval_arg(0)) < Self::to_number(&eval_arg(1))),
            "lte" => Value::Bool(Self::to_number(&eval_arg(0)) <= Self::to_number(&eval_arg(1))),
            "and" => Value::Bool(
                args.map(|list| list.iter().all(|c| Self::to_bool(&Self::eval_node(c, data, depth + 1))))
                    .unwrap_or(true),
            ),
            "or" => Value::Bool(
                args.map(|list| list.iter().any(|c| Self::to_bool(&Self::eval_node(c, data, depth + 1))))
                    .unwrap_or(false),
            ),
            "not" => Value::Bool(!Self::to_bool(&eval_arg(0))),
            "if" => {
                let cond = obj
                    .get("cond")
                    .map(|c| Self::eval_node(c, data, depth + 1))
                    .unwrap_or(Value::Bool(false));
                let branch = if Self::to_bool(&cond) {
                    obj.get("then")
                } else {
                    obj.get("else")
                };
                branch
                    .map(|b| Self::eval_node(b, data, depth + 1))
                    .unwrap_or(Value::Null)
            }
            "coalesce" => {
                if let Some(list) = args {
                    for c in list {
                        let val = Self::eval_node(c, data, depth + 1);
                        let empty_str = val.as_str().is_some_and(str::is_empty);
                        if !val.is_null() && !empty_str {
                            return val;
                        }
                    }
                }
                Value::Null
            }
            _ => Value::Null,
        }
    }

    /// Evaluate all declarative `computed` fields in `schema` in order and populate `payload`.
    pub fn apply_computed_fields(schema: &Value, payload: &mut Map<String, Value>) {
        let mut leaves = Vec::new();
        if let Some(fields) = schema
            .get("form")
            .and_then(|f| f.get("fields"))
            .and_then(Value::as_array)
        {
            Self::collect_leaf_fields(fields, &mut leaves);
        }
        for field in leaves {
            let Some(obj) = field.as_object() else {
                continue;
            };
            let name = obj.get("name").and_then(Value::as_str).unwrap_or("").trim();
            let Some(computed) = obj.get("computed") else {
                continue;
            };
            if !name.is_empty() && computed.is_object() {
                let value = Self::evaluate_expression(computed, payload);
                payload.insert(name.to_owned(), value);
            }
        }
    }

    /// Apply declarative `upcast` schema-evolution rules to upgrade an older payload.
    pub fn upcast_payload(schema: &Value, payload: &mut Map<String, Value>, from_version: u32) {
        let Some(rules) = schema.get("upcast").and_then(Value::as_array) else {
            return;
        };
        let mut sorted: Vec<(u32, &Map<String, Value>)> = rules
            .iter()
            .filter_map(|r| {
                let obj = r.as_object()?;
                let v = obj.get("from_version").and_then(Value::as_u64)? as u32;
                (v >= 1).then_some((v, obj))
            })
            .collect();
        sorted.sort_by_key(|(v, _)| *v);

        for (rule_version, rule) in sorted {
            if from_version > rule_version {
                continue;
            }
            if let Some(rename) = rule.get("rename").and_then(Value::as_object) {
                for (old_name, new_name_val) in rename {
                    if let Some(new_name) = new_name_val.as_str()
                        && payload.contains_key(old_name)
                        && !payload.contains_key(new_name)
                        && let Some(val) = payload.remove(old_name)
                    {
                        payload.insert(new_name.to_owned(), val);
                    }
                }
            }
            if let Some(copy) = rule.get("copy").and_then(Value::as_object) {
                for (source, target_val) in copy {
                    if let Some(target) = target_val.as_str()
                        && let Some(val) = payload.get(source).cloned()
                        && payload.get(target).is_none_or(Value::is_null)
                    {
                        payload.insert(target.to_owned(), val);
                    }
                }
            }
            if let Some(defaults) = rule.get("defaults").and_then(Value::as_object) {
                for (field, default_val) in defaults {
                    if payload.get(field).is_none_or(Value::is_null) {
                        payload.insert(field.clone(), default_val.clone());
                    }
                }
            }
        }
    }

    /// Convert a module's `workflows` definition into canonical PolyPanel `ActionSchema[]` JSON.
    pub fn workflow_action_schemas(schema: &Value) -> Vec<Value> {
        let Some(transitions) = schema
            .get("workflows")
            .and_then(|w| w.get("transitions"))
            .and_then(Value::as_array)
        else {
            return Vec::new();
        };

        let mut actions = Vec::new();
        for transition in transitions {
            let Some(obj) = transition.as_object() else {
                continue;
            };
            let name = obj.get("name").and_then(Value::as_str).unwrap_or("").trim();
            if name.is_empty() {
                continue;
            }
            let label = obj
                .get("label")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(name);
            actions.push(json!({
                "name": format!("workflow:{name}"),
                "label": label,
                "icon": obj.get("icon").and_then(Value::as_str),
                "color": obj.get("color").and_then(Value::as_str).unwrap_or("primary"),
                "requiresConfirmation": obj.get("requiresConfirmation").and_then(Value::as_bool).unwrap_or(false),
                "modalHeading": label,
                "modalDescription": obj.get("modalDescription").and_then(Value::as_str),
                "modalSubmitLabel": label,
                "deselect": false,
                "form": Value::Null,
            }));
        }
        actions
    }

    /// Return action names (`workflow:{name}`) that must be hidden for `record` given its current state.
    pub fn hidden_workflow_actions(schema: &Value, record: &Map<String, Value>) -> Vec<String> {
        let Some(wf) = schema.get("workflows").and_then(Value::as_object) else {
            return Vec::new();
        };
        let field = wf.get("field").and_then(Value::as_str).unwrap_or("");
        let initial = wf.get("initial").and_then(Value::as_str).unwrap_or("");
        let current = record
            .get(field)
            .map(Self::to_text)
            .unwrap_or_else(|| initial.to_owned());

        let Some(transitions) = wf.get("transitions").and_then(Value::as_array) else {
            return Vec::new();
        };

        let mut hidden = Vec::new();
        for tr in transitions {
            let Some(obj) = tr.as_object() else {
                continue;
            };
            let name = obj.get("name").and_then(Value::as_str).unwrap_or("").trim();
            let allowed = obj.get("from").and_then(Value::as_array).is_some_and(|from| {
                from.iter()
                    .any(|v| v.as_str() == Some("*") || v.as_str() == Some(current.as_str()))
            });
            if !name.is_empty() && !allowed {
                hidden.push(format!("workflow:{name}"));
            }
        }
        hidden
    }

    /// Validate and apply workflow transition `transition_name`, returning the updated payload and transition label.
    pub fn apply_transition(
        schema: &Value,
        record: &Map<String, Value>,
        transition_name: &str,
    ) -> std::result::Result<(Map<String, Value>, String), String> {
        let Some(wf) = schema.get("workflows").and_then(Value::as_object) else {
            return Err("This module does not define a workflow.".to_owned());
        };
        let clean_name = transition_name.strip_prefix("workflow:").unwrap_or(transition_name);
        let field = wf.get("field").and_then(Value::as_str).unwrap_or("");
        let initial = wf.get("initial").and_then(Value::as_str).unwrap_or("");
        let current = record
            .get(field)
            .map(Self::to_text)
            .unwrap_or_else(|| initial.to_owned());

        let Some(transitions) = wf.get("transitions").and_then(Value::as_array) else {
            return Err("This module has no workflow transitions.".to_owned());
        };

        for tr in transitions {
            let Some(obj) = tr.as_object() else {
                continue;
            };
            if obj.get("name").and_then(Value::as_str) != Some(clean_name) {
                continue;
            }
            let allowed = obj.get("from").and_then(Value::as_array).is_some_and(|from| {
                from.iter()
                    .any(|v| v.as_str() == Some("*") || v.as_str() == Some(current.as_str()))
            });
            if !allowed {
                return Err(format!(
                    "Transition `{clean_name}` is not allowed from state `{current}`."
                ));
            }
            let to = obj.get("to").and_then(Value::as_str).unwrap_or("").to_owned();
            let label = obj
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or(clean_name)
                .to_owned();
            let mut next = record.clone();
            next.insert(field.to_owned(), Value::String(to));
            Self::apply_computed_fields(schema, &mut next);
            return Ok((next, label));
        }

        Err(format!("Unknown workflow transition `{clean_name}`."))
    }

    fn collect_leaf_fields<'a>(fields: &'a [Value], out: &mut Vec<&'a Value>) {
        for field in fields {
            let Some(obj) = field.as_object() else {
                continue;
            };
            let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("");
            if kind != "repeater"
                && kind != "builder"
                && let Some(children) = obj.get("schema").and_then(Value::as_array)
            {
                Self::collect_leaf_fields(children, out);
            } else {
                out.push(field);
            }
        }
    }

    fn num_value(n: f64) -> Value {
        if !n.is_finite() {
            return Value::Number(Number::from(0));
        }
        if n.fract() == 0.0 && n >= i64::MIN as f64 && n <= i64::MAX as f64 {
            return Value::Number(Number::from(n as i64));
        }
        Number::from_f64(n)
            .map(Value::Number)
            .unwrap_or_else(|| Value::Number(Number::from(0)))
    }

    fn to_number(val: &Value) -> f64 {
        match val {
            Value::Number(n) => n.as_f64().filter(|f| f.is_finite()).unwrap_or(0.0),
            Value::Bool(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            Value::String(s) => s.trim().parse::<f64>().ok().filter(|f| f.is_finite()).unwrap_or(0.0),
            _ => 0.0,
        }
    }

    fn to_bool(val: &Value) -> bool {
        match val {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
            Value::String(s) => {
                let t = s.trim().to_ascii_lowercase();
                !t.is_empty() && t != "0" && t != "false"
            }
            Value::Array(arr) => !arr.is_empty(),
            Value::Object(map) => !map.is_empty(),
        }
    }

    fn to_text(val: &Value) -> String {
        match val {
            Value::Null => String::new(),
            Value::Bool(b) => if *b { "true" } else { "false" }.to_owned(),
            Value::Number(n) => n.to_string(),
            Value::String(s) => s.clone(),
            other => other.to_string(),
        }
    }
}

const RBAC_LAYOUT_KINDS: &[&str] = &["section", "grid", "flex", "fieldset", "tabs", "tab", "wizard", "step"];

/// Server-side Field-Level RBAC evaluator enforcing `field.permissions.view` and
/// `field.permissions.edit` across forms, tables, infolists, record payloads, writes,
/// and revision audit trails (parity with `@polypanel/core` & PHP `FieldRbac`).
pub struct FieldRbac;

impl FieldRbac {
    pub fn can_view(field: &Value, roles: &[String]) -> bool {
        let Some(view_roles) = field
            .get("permissions")
            .and_then(|p| p.get("view"))
            .and_then(Value::as_array)
        else {
            return true;
        };
        if view_roles.is_empty() {
            return false;
        }
        view_roles
            .iter()
            .filter_map(Value::as_str)
            .any(|allowed| roles.iter().any(|r| r == allowed))
    }

    pub fn can_edit(field: &Value, roles: &[String]) -> bool {
        if !Self::can_view(field, roles) {
            return false;
        }
        let Some(edit_roles) = field
            .get("permissions")
            .and_then(|p| p.get("edit"))
            .and_then(Value::as_array)
        else {
            return true;
        };
        if edit_roles.is_empty() {
            return false;
        }
        edit_roles
            .iter()
            .filter_map(Value::as_str)
            .any(|allowed| roles.iter().any(|r| r == allowed))
    }

    pub fn filter_form(mut form: Value, roles: &[String]) -> Value {
        if let Some(fields) = form.get("fields").and_then(Value::as_array) {
            let filtered = Self::filter_fields(fields, roles);
            if let Some(obj) = form.as_object_mut() {
                obj.insert("fields".to_owned(), Value::Array(filtered));
            }
        }
        form
    }

    pub fn filter_infolist(mut infolist: Value, raw_schema: &Value, roles: &[String]) -> Value {
        let leaf_map = Self::leaf_permission_map(raw_schema);
        if let Some(fields) = infolist.get("fields").and_then(Value::as_array) {
            let filtered = Self::filter_infolist_nodes(fields, &leaf_map, roles);
            if let Some(obj) = infolist.as_object_mut() {
                obj.insert("fields".to_owned(), Value::Array(filtered));
            }
        }
        infolist
    }

    pub fn filter_table(mut table: Value, raw_schema: &Value, roles: &[String]) -> Value {
        let leaf_map = Self::leaf_permission_map(raw_schema);
        let Some(obj) = table.as_object_mut() else {
            return table;
        };

        if let Some(cols) = obj.get("columns").and_then(Value::as_array) {
            let filtered: Vec<Value> = cols
                .iter()
                .filter(|col| {
                    let name = col.get("name").and_then(Value::as_str).unwrap_or("");
                    leaf_map.get(name).is_none_or(|f| Self::can_view(f, roles))
                })
                .cloned()
                .collect();
            obj.insert("columns".to_owned(), Value::Array(filtered));
        }

        if let Some(filters) = obj.get("filters").and_then(Value::as_array) {
            let filtered: Vec<Value> = filters
                .iter()
                .filter(|flt| {
                    let target = flt
                        .get("column")
                        .or_else(|| flt.get("name"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    leaf_map.get(target).is_none_or(|f| Self::can_view(f, roles))
                })
                .cloned()
                .collect();
            obj.insert("filters".to_owned(), Value::Array(filtered));
        }

        table
    }

    pub fn redact_record(raw_schema: &Value, mut record: Value, roles: &[String]) -> Value {
        if let Some(obj) = record.as_object_mut() {
            for (name, field) in Self::leaf_permission_map(raw_schema) {
                if !Self::can_view(&field, roles) {
                    obj.remove(&name);
                }
            }
        }
        record
    }

    /// `schema` with only the table columns and filters `roles` may view, so a query can't search,
    /// sort, or filter by a hidden field.
    pub fn schema_for_read(schema: &crate::engine::SchemaRecord, roles: &[String]) -> crate::engine::SchemaRecord {
        let mut cloned = schema.clone();
        if let Some(table) = schema.schema.get("table").filter(|table| table.is_object()) {
            let filtered = Self::filter_table(table.clone(), &schema.schema, roles);
            if let Some(obj) = cloned.schema.as_object_mut() {
                obj.insert("table".to_owned(), filtered);
            }
        }
        cloned
    }

    pub fn schema_for_write(schema: &crate::engine::SchemaRecord, roles: &[String]) -> crate::engine::SchemaRecord {
        let mut cloned = schema.clone();
        if let Some(fields) = cloned
            .schema
            .get("form")
            .and_then(|f| f.get("fields"))
            .and_then(Value::as_array)
        {
            let marked = Self::mark_uneditable_read_only(fields, roles);
            if let Some(form_obj) = cloned.schema.get_mut("form").and_then(Value::as_object_mut) {
                form_obj.insert("fields".to_owned(), Value::Array(marked));
            }
        }
        cloned
    }

    pub fn merge_protected_values(
        raw_schema: &Value,
        normalized: &mut Map<String, Value>,
        existing: Option<&Map<String, Value>>,
        roles: &[String],
    ) {
        for (name, field) in Self::leaf_permission_map(raw_schema) {
            if Self::can_edit(&field, roles) {
                continue;
            }
            normalized.remove(&name);
            if let Some(prev) = existing {
                if let Some(val) = prev.get(&name) {
                    normalized.insert(name, val.clone());
                }
            } else if let Some(default_val) = field.get("default") {
                normalized.insert(name, default_val.clone());
            }
        }
    }

    pub fn redact_revisions(raw_schema: &Value, revisions: Vec<Value>, roles: &[String]) -> Vec<Value> {
        let leaf_map = Self::leaf_permission_map(raw_schema);
        let mut hidden: std::collections::HashSet<String> = leaf_map
            .iter()
            .filter(|(_, field)| !Self::can_view(field, roles))
            .map(|(name, _)| name.clone())
            .collect();
        if hidden.is_empty() {
            return revisions;
        }

        // Older revisions hold hidden fields under the names they had before they were renamed.
        let mut rules: Vec<&Value> = raw_schema
            .get("upcast")
            .and_then(Value::as_array)
            .map(|rules| rules.iter().collect())
            .unwrap_or_default();
        rules.sort_by_key(|rule| std::cmp::Reverse(rule.get("from_version").and_then(Value::as_u64).unwrap_or(0)));
        for rule in rules {
            for kind in ["copy", "rename"] {
                for (old, new) in rule.get(kind).and_then(Value::as_object).into_iter().flatten() {
                    if new.as_str().is_some_and(|new| hidden.contains(new)) && !leaf_map.contains_key(old) {
                        hidden.insert(old.clone());
                    }
                }
            }
        }

        revisions
            .into_iter()
            .map(|mut rev| {
                if let Some(obj) = rev.as_object_mut() {
                    for payload_key in ["before_payload", "after_payload"] {
                        if let Some(payload_obj) = obj.get_mut(payload_key).and_then(Value::as_object_mut) {
                            for h in &hidden {
                                payload_obj.remove(h);
                            }
                        }
                    }
                    if let Some(changed) = obj.get_mut("changed_fields").and_then(Value::as_array_mut) {
                        changed.retain(|f| f.as_str().is_none_or(|name| !hidden.contains(name)));
                    }
                }
                rev
            })
            .collect()
    }

    pub fn leaf_permission_map(raw_schema: &Value) -> std::collections::HashMap<String, Value> {
        let mut map = std::collections::HashMap::new();
        if let Some(fields) = raw_schema
            .get("form")
            .and_then(|f| f.get("fields"))
            .and_then(Value::as_array)
        {
            Self::collect_leaves(fields, &mut map);
        }
        map
    }

    fn collect_leaves(fields: &[Value], map: &mut std::collections::HashMap<String, Value>) {
        for field in fields {
            let Some(obj) = field.as_object() else {
                continue;
            };
            let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("");
            if RBAC_LAYOUT_KINDS.contains(&kind) {
                if let Some(children) = obj.get("schema").and_then(Value::as_array) {
                    Self::collect_leaves(children, map);
                }
                continue;
            }
            let name = obj.get("name").and_then(Value::as_str).unwrap_or("").trim();
            if !name.is_empty() {
                map.insert(name.to_owned(), field.clone());
            }
        }
    }

    fn filter_fields(fields: &[Value], roles: &[String]) -> Vec<Value> {
        let mut out = Vec::new();
        for field in fields {
            if !Self::can_view(field, roles) {
                continue;
            }
            let Some(mut obj) = field.as_object().cloned() else {
                continue;
            };
            let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("");
            if RBAC_LAYOUT_KINDS.contains(&kind) {
                if let Some(children) = obj.get("schema").and_then(Value::as_array) {
                    obj.insert("schema".to_owned(), Value::Array(Self::filter_fields(children, roles)));
                }
                out.push(Value::Object(obj));
                continue;
            }
            if !Self::can_edit(field, roles) {
                obj.insert("readOnly".to_owned(), Value::Bool(true));
            }
            out.push(Value::Object(obj));
        }
        out
    }

    fn filter_infolist_nodes(
        nodes: &[Value],
        leaf_map: &std::collections::HashMap<String, Value>,
        roles: &[String],
    ) -> Vec<Value> {
        let mut out = Vec::new();
        for node in nodes {
            if !Self::can_view(node, roles) {
                continue;
            }
            let Some(mut obj) = node.as_object().cloned() else {
                continue;
            };
            let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("");
            if RBAC_LAYOUT_KINDS.contains(&kind) {
                if let Some(children) = obj.get("schema").and_then(Value::as_array) {
                    obj.insert(
                        "schema".to_owned(),
                        Value::Array(Self::filter_infolist_nodes(children, leaf_map, roles)),
                    );
                }
                out.push(Value::Object(obj));
                continue;
            }
            let name = obj.get("name").and_then(Value::as_str).unwrap_or("");
            if !name.is_empty()
                && let Some(form_field) = leaf_map.get(name)
                && !Self::can_view(form_field, roles)
            {
                continue;
            }
            out.push(Value::Object(obj));
        }
        out
    }

    fn mark_uneditable_read_only(fields: &[Value], roles: &[String]) -> Vec<Value> {
        let mut out = Vec::new();
        for field in fields {
            let Some(mut obj) = field.as_object().cloned() else {
                continue;
            };
            let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("");
            if RBAC_LAYOUT_KINDS.contains(&kind) {
                if let Some(children) = obj.get("schema").and_then(Value::as_array) {
                    obj.insert(
                        "schema".to_owned(),
                        Value::Array(Self::mark_uneditable_read_only(children, roles)),
                    );
                }
                out.push(Value::Object(obj));
                continue;
            }
            if !Self::can_edit(field, roles) {
                obj.insert("readOnly".to_owned(), Value::Bool(true));
                obj.insert("required".to_owned(), Value::Bool(false));
            }
            out.push(Value::Object(obj));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn evaluates_arithmetic_conditional_and_concat_ast() {
        let mut data = Map::new();
        data.insert("qty".to_owned(), json!(3));
        data.insert("unit_price".to_owned(), json!(49.5));
        data.insert("tax_rate".to_owned(), json!(0.14));

        let expr = json!({
            "op": "round",
            "precision": 2,
            "args": [{
                "op": "mul",
                "args": [
                    { "op": "mul", "args": [{ "op": "field", "name": "qty" }, { "op": "field", "name": "unit_price" }] },
                    { "op": "add", "args": [{ "op": "literal", "value": 1 }, { "op": "field", "name": "tax_rate" }] }
                ]
            }]
        });

        assert_eq!(DeclarativeLogic::evaluate_expression(&expr, &data), json!(169.29));
    }

    #[test]
    fn upcasts_v1_payload_and_enforces_workflow_transitions() {
        let schema = json!({
            "workflows": {
                "field": "status",
                "initial": "draft",
                "transitions": [
                    { "name": "approve", "label": "Approve", "from": ["draft"], "to": "approved" }
                ]
            },
            "upcast": [
                { "from_version": 1, "rename": { "amount": "subtotal" }, "defaults": { "status": "draft" } }
            ]
        });

        let mut payload = Map::new();
        payload.insert("amount".to_owned(), json!(200));
        DeclarativeLogic::upcast_payload(&schema, &mut payload, 1);
        assert_eq!(payload.get("subtotal"), Some(&json!(200)));
        assert_eq!(payload.get("status"), Some(&json!("draft")));

        let (next, label) = DeclarativeLogic::apply_transition(&schema, &payload, "workflow:approve").unwrap();
        assert_eq!(label, "Approve");
        assert_eq!(next.get("status"), Some(&json!("approved")));

        // Illegal transition from approved -> approve should fail.
        assert!(DeclarativeLogic::apply_transition(&schema, &next, "approve").is_err());
    }

    #[test]
    fn enforces_field_level_rbac_across_forms_tables_and_records() {
        let schema = json!({
            "form": {
                "columns": 1,
                "fields": [
                    { "name": "name", "kind": "text" },
                    {
                        "name": "salary",
                        "kind": "number",
                        "permissions": { "view": ["admin", "hr"], "edit": ["admin"] }
                    }
                ]
            },
            "table": {
                "columns": [
                    { "name": "name", "format": { "type": "text" } },
                    { "name": "salary", "format": { "type": "number" } }
                ]
            }
        });

        let staff = vec!["staff".to_owned()];
        let hr = vec!["hr".to_owned()];
        let admin = vec!["admin".to_owned()];

        let staff_form = FieldRbac::filter_form(schema["form"].clone(), &staff);
        assert_eq!(staff_form["fields"].as_array().unwrap().len(), 1);

        let hr_form = FieldRbac::filter_form(schema["form"].clone(), &hr);
        assert_eq!(hr_form["fields"].as_array().unwrap().len(), 2);
        assert_eq!(hr_form["fields"][1]["readOnly"], json!(true));

        let admin_form = FieldRbac::filter_form(schema["form"].clone(), &admin);
        assert!(admin_form["fields"][1].get("readOnly").is_none());

        let redacted = FieldRbac::redact_record(&schema, json!({"id": 1, "name": "Sara", "salary": 9500}), &staff);
        assert!(redacted.get("salary").is_none());
        assert_eq!(redacted["name"], json!("Sara"));
    }
}
