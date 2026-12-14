//! Helpers for testing your own resources over HTTP, in the spirit of Filament's testing helpers:
//! open a resource's list, search, filter, and sort it, fill its forms, and run its actions, then
//! assert on what the panel showed or saved.
//!
//! ```ignore
//! use polypanel::testing::ResourceTest;
//!
//! #[laravel::test]
//! async fn products_are_listed_and_created(app: Application) {
//!     let admin = create!(User::factory()).await.unwrap();
//!     let products = ResourceTest::new(&app, "products").acting_as(&admin);
//!
//!     products
//!         .search("keyboard")
//!         .list()
//!         .await
//!         .assert_can_see("name", ["Mechanical Keyboard"])
//!         .assert_cannot_see("name", ["Gaming Mouse"]);
//!
//!     products
//!         .create(json!({ "name": "Desk Mat", "sku": "DM-001", "price": 19 }))
//!         .await
//!         .assert_saved();
//!     products.create(json!({})).await.assert_errors(["name", "sku"]);
//! }
//! ```
//!
//! Requests go to the resource's routes as the browser sends them, so policies, validation,
//! hooks, and tenancy all apply.

use laravel::Application;
use laravel::testing::{MakesHttpRequests, TestRequest, TestResponse};
use serde_json::{Map, Value, json};

use crate::panel::Panels;

type Acting<'a> = Box<dyn Fn(TestRequest) -> TestRequest + 'a>;

/// A resource of one of the application's panels, to test. Build one with [`new`](Self::new);
/// the list query methods return a copy with the query changed.
pub struct ResourceTest<'a> {
    app: &'a Application,
    slug: String,
    panel: Option<String>,
    tenant: Option<String>,
    acting: Option<std::rc::Rc<Acting<'a>>>,
    query: Vec<(String, String)>,
}

impl Clone for ResourceTest<'_> {
    fn clone(&self) -> Self {
        Self {
            app: self.app,
            slug: self.slug.clone(),
            panel: self.panel.clone(),
            tenant: self.tenant.clone(),
            acting: self.acting.clone(),
            query: self.query.clone(),
        }
    }
}

impl<'a> ResourceTest<'a> {
    /// The resource with the slug `slug`, such as `products`, in the application's first panel.
    pub fn new(app: &'a Application, slug: impl Into<String>) -> Self {
        Self {
            app,
            slug: slug.into(),
            panel: None,
            tenant: None,
            acting: None,
            query: Vec::new(),
        }
    }

    /// Use the panel with this id instead of the first one.
    #[must_use]
    pub fn panel(mut self, id: impl Into<String>) -> Self {
        self.panel = Some(id.into());
        self
    }

    /// In a tenant panel, work in the tenant with this slug.
    #[must_use]
    pub fn tenant(mut self, slug: impl Into<String>) -> Self {
        self.tenant = Some(slug.into());
        self
    }

    /// Send every request as `user`.
    #[must_use]
    pub fn acting_as<U: laravel::auth::Authenticatable>(mut self, user: &'a U) -> Self {
        self.acting = Some(std::rc::Rc::new(Box::new(move |request: TestRequest| {
            request.acting_as(user)
        })));
        self
    }

    /// List the records matching `term`, as the table's search box does.
    #[must_use]
    pub fn search(&self, term: impl Into<String>) -> Self {
        self.clone().with("search", term)
    }

    /// Sort the list by `column`, ascending.
    #[must_use]
    pub fn sort(&self, column: impl Into<String>) -> Self {
        self.clone().with("sort", column).with("direction", "asc")
    }

    /// Sort the list by `column`, descending.
    #[must_use]
    pub fn sort_desc(&self, column: impl Into<String>) -> Self {
        self.clone().with("sort", column).with("direction", "desc")
    }

    /// Filter the list with the filter `name` set to `value`.
    #[must_use]
    pub fn filter(&self, name: &str, value: impl Into<String>) -> Self {
        self.clone().with(&format!("filters[{name}]"), value)
    }

    /// Show `rows` records a page.
    #[must_use]
    pub fn per_page(&self, rows: u64) -> Self {
        self.clone().with("per_page", rows.to_string())
    }

    fn with(mut self, key: &str, value: impl Into<String>) -> Self {
        self.query.retain(|(existing, _)| existing != key);
        self.query.push((key.to_owned(), value.into()));
        self
    }

    /// The resource's URL, with `segments` after it.
    async fn url(&self, segments: &[&str]) -> String {
        let mut url = match &self.panel {
            Some(id) => laravel::resolve::<Panels>()
                .await
                .expect("PolyPanel's service provider isn't registered")
                .get(id)
                .unwrap_or_else(|| panic!("the application has no panel with the id `{id}`"))
                .path()
                .to_owned(),
            // The first panel the service provider was given.
            None => laravel::resolve::<crate::panel::Panel>()
                .await
                .expect("PolyPanel's service provider isn't registered")
                .path()
                .to_owned(),
        };
        if let Some(tenant) = &self.tenant {
            url.push('/');
            url.push_str(tenant);
        }
        url.push('/');
        url.push_str(&self.slug);
        for segment in segments {
            url.push('/');
            url.push_str(segment);
        }
        url
    }

    fn send(&self, request: TestRequest) -> TestRequest {
        match &self.acting {
            Some(acting) => acting(request),
            None => request,
        }
    }

    /// Open the list page, with the query the search, filter, and sort methods built.
    pub async fn list(&self) -> ListPage {
        let mut url = self.url(&[]).await;
        if !self.query.is_empty() {
            let query: Vec<String> = self
                .query
                .iter()
                .map(|(key, value)| format!("{}={}", encode(key), encode(value)))
                .collect();
            url = format!("{url}?{}", query.join("&"));
        }
        ListPage::new(self.send(self.app.get(url)).await)
    }

    /// Open the create page.
    pub async fn create_page(&self) -> FormPage {
        FormPage::new(self.send(self.app.get(self.url(&["create"]).await)).await)
    }

    /// Open the edit page of the record with the key `key`.
    pub async fn edit_page(&self, key: impl ToString) -> FormPage {
        let url = self.url(&[&key.to_string(), "edit"]).await;
        FormPage::new(self.send(self.app.get(url)).await)
    }

    /// Open the view page of the record with the key `key`.
    pub async fn view(&self, key: impl ToString) -> RecordPage {
        let url = self.url(&[&key.to_string()]).await;
        RecordPage::new(self.send(self.app.get(url)).await)
    }

    /// Submit the create form with `data`.
    pub async fn create(&self, data: Value) -> Saved {
        let url = self.url(&[]).await;
        Saved(self.send(self.app.post(url)).json(data).await)
    }

    /// Submit the edit form of the record with the key `key` with `data`.
    pub async fn edit(&self, key: impl ToString, data: Value) -> Saved {
        let url = self.url(&[&key.to_string()]).await;
        Saved(self.send(self.app.put(url)).json(data).await)
    }

    /// Delete the record with the key `key`.
    pub async fn delete(&self, key: impl ToString) -> Saved {
        let url = self.url(&[&key.to_string()]).await;
        Saved(self.send(self.app.delete(url)).await)
    }

    /// Run the record action `name` on the record with the key `key`, with its form's `data`.
    pub async fn record_action(&self, name: &str, key: impl Into<Value>, data: Value) -> Saved {
        self.action("record", name, json!({ "_record": key.into() }), data)
            .await
    }

    /// Run the bulk action `name` on the records with these keys, with its form's `data`.
    pub async fn bulk_action<K: Into<Value>>(
        &self,
        name: &str,
        keys: impl IntoIterator<Item = K>,
        data: Value,
    ) -> Saved {
        let keys: Vec<Value> = keys.into_iter().map(Into::into).collect();
        self.action("bulk", name, json!({ "_ids": keys }), data).await
    }

    /// Run the header action `name`, with its form's `data`.
    pub async fn header_action(&self, name: &str, data: Value) -> Saved {
        self.action("header", name, json!({}), data).await
    }

    async fn action(&self, scope: &str, name: &str, mut body: Value, data: Value) -> Saved {
        if let (Some(body), Value::Object(data)) = (body.as_object_mut(), data) {
            body.extend(data);
        }
        let url = self.url(&["actions", scope, name]).await;
        Saved(self.send(self.app.post(url)).json(body).await)
    }
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// The text of a value, as a table shows it.
fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// The props of an Inertia page; none for another response, such as a redirect to the login
/// page, which the caller checks with `response()`.
#[track_caller]
fn page_props(response: &TestResponse) -> Map<String, Value> {
    if !response.status().is_success() {
        return Map::new();
    }
    let page = response.assert_inertia();
    let mut props = Map::new();
    for key in ["records", "table", "form", "record", "resource", "actions", "infolist"] {
        if let Some(value) = page.prop(key) {
            props.insert(key.to_owned(), value.clone());
        }
    }
    props
}

/// A resource's list page.
pub struct ListPage {
    response: TestResponse,
    props: Map<String, Value>,
}

impl ListPage {
    #[track_caller]
    fn new(response: TestResponse) -> Self {
        let props = page_props(&response);
        Self { response, props }
    }

    /// The response, for other assertions.
    pub fn response(&self) -> &TestResponse {
        &self.response
    }

    fn prop(&self, key: &str) -> &Value {
        self.props.get(key).unwrap_or(&Value::Null)
    }

    /// The records on the page.
    pub fn records(&self) -> Vec<Map<String, Value>> {
        self.prop("records")["data"]
            .as_array()
            .map(|rows| rows.iter().filter_map(|row| row.as_object().cloned()).collect())
            .unwrap_or_default()
    }

    fn values(&self, column: &str) -> Vec<String> {
        self.records()
            .iter()
            .map(|row| row.get(column).map(text).unwrap_or_default())
            .collect()
    }

    /// Assert that the page lists records whose `column` holds each of `values`.
    #[track_caller]
    pub fn assert_can_see<V: ToString>(&self, column: &str, values: impl IntoIterator<Item = V>) -> &Self {
        let shown = self.values(column);
        for value in values {
            let value = value.to_string();
            assert!(
                shown.contains(&value),
                "expected the list to show {column} `{value}`, but it shows {shown:?}"
            );
        }
        self
    }

    /// Assert that the page lists no record whose `column` holds any of `values`.
    #[track_caller]
    pub fn assert_cannot_see<V: ToString>(&self, column: &str, values: impl IntoIterator<Item = V>) -> &Self {
        let shown = self.values(column);
        for value in values {
            let value = value.to_string();
            assert!(
                !shown.contains(&value),
                "expected the list not to show {column} `{value}`, but it does"
            );
        }
        self
    }

    /// Assert that the page lists the records with `column` in this order.
    #[track_caller]
    pub fn assert_order<V: ToString>(&self, column: &str, values: impl IntoIterator<Item = V>) -> &Self {
        let expected: Vec<String> = values.into_iter().map(|value| value.to_string()).collect();
        let shown = self.values(column);
        assert_eq!(
            shown, expected,
            "the list's {column} values aren't in the expected order"
        );
        self
    }

    /// Assert how many records match, on every page.
    #[track_caller]
    pub fn assert_count(&self, count: u64) -> &Self {
        let total = self.prop("records")["total"]
            .as_u64()
            .unwrap_or(self.records().len() as u64);
        assert_eq!(total, count, "expected {count} records, but {total} match");
        self
    }

    fn names(&self, key: &str) -> Vec<String> {
        self.prop("table")[key]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item["name"].as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }

    #[track_caller]
    fn assert_named(&self, key: &str, what: &str, name: &str, exists: bool) -> &Self {
        let names = self.names(key);
        assert_eq!(
            names.iter().any(|existing| existing == name),
            exists,
            "expected the table {} the {what} `{name}`; it has {names:?}",
            if exists { "to have" } else { "not to have" },
        );
        self
    }

    /// Assert that the table has the column `name`.
    #[track_caller]
    pub fn assert_column_exists(&self, name: &str) -> &Self {
        self.assert_named("columns", "column", name, true)
    }

    /// Assert that the table has no column `name`, as when a policy hides it.
    #[track_caller]
    pub fn assert_column_missing(&self, name: &str) -> &Self {
        self.assert_named("columns", "column", name, false)
    }

    /// Assert that the table has the filter `name`.
    #[track_caller]
    pub fn assert_filter_exists(&self, name: &str) -> &Self {
        self.assert_named("filters", "filter", name, true)
    }

    /// Assert that the table has the record action `name`.
    #[track_caller]
    pub fn assert_action_exists(&self, name: &str) -> &Self {
        self.assert_named("actions", "action", name, true)
    }

    /// Assert that the table has no record action `name`.
    #[track_caller]
    pub fn assert_action_missing(&self, name: &str) -> &Self {
        self.assert_named("actions", "action", name, false)
    }

    /// Assert that the table has the bulk action `name`.
    #[track_caller]
    pub fn assert_bulk_action_exists(&self, name: &str) -> &Self {
        self.assert_named("bulkActions", "bulk action", name, true)
    }

    /// Assert that the table has the header action `name`.
    #[track_caller]
    pub fn assert_header_action_exists(&self, name: &str) -> &Self {
        self.assert_named("headerActions", "header action", name, true)
    }

    /// Assert that the record action `name` is hidden on the record whose `column` is `value`.
    #[track_caller]
    pub fn assert_action_hidden_for(&self, name: &str, column: &str, value: impl ToString) -> &Self {
        let value = value.to_string();
        let row = self
            .records()
            .into_iter()
            .find(|row| row.get(column).map(text).as_deref() == Some(value.as_str()))
            .unwrap_or_else(|| panic!("the list shows no record with {column} `{value}`"));
        let hidden = row
            .get("_hiddenActions")
            .and_then(Value::as_array)
            .is_some_and(|hidden| hidden.iter().any(|action| action == name));
        assert!(
            hidden,
            "expected the `{name}` action to be hidden for {column} `{value}`"
        );
        self
    }
}

/// The fields of a form schema, at any depth of its layouts.
fn fields(schema: &Value, out: &mut Vec<Map<String, Value>>) {
    match schema {
        Value::Array(items) => items.iter().for_each(|item| fields(item, out)),
        Value::Object(object) => {
            if object.get("name").is_some_and(Value::is_string) && object.get("kind").is_some_and(Value::is_string) {
                out.push(object.clone());
            }
            for value in object.values() {
                if value.is_array() || value.is_object() {
                    fields(value, out);
                }
            }
        }
        _ => {}
    }
}

/// A resource's create or edit page.
pub struct FormPage {
    response: TestResponse,
    props: Map<String, Value>,
}

impl FormPage {
    #[track_caller]
    fn new(response: TestResponse) -> Self {
        let props = page_props(&response);
        Self { response, props }
    }

    /// The response, for other assertions.
    pub fn response(&self) -> &TestResponse {
        &self.response
    }

    fn prop(&self, key: &str) -> &Value {
        self.props.get(key).unwrap_or(&Value::Null)
    }

    fn field(&self, name: &str) -> Option<Map<String, Value>> {
        let mut found = Vec::new();
        fields(self.prop("form"), &mut found);
        found.into_iter().find(|field| field["name"] == name)
    }

    /// Assert that the form has the field `name`, inside any layout.
    #[track_caller]
    pub fn assert_field_exists(&self, name: &str) -> &Self {
        assert!(
            self.field(name).is_some(),
            "expected the form to have the field `{name}`"
        );
        self
    }

    /// Assert that the form has no field `name`.
    #[track_caller]
    pub fn assert_field_missing(&self, name: &str) -> &Self {
        assert!(
            self.field(name).is_none(),
            "expected the form not to have the field `{name}`"
        );
        self
    }

    /// Assert that the field `name` is required.
    #[track_caller]
    pub fn assert_field_required(&self, name: &str) -> &Self {
        let field = self
            .field(name)
            .unwrap_or_else(|| panic!("the form has no field `{name}`"));
        assert!(
            field.get("required") == Some(&Value::Bool(true)),
            "expected the field `{name}` to be required"
        );
        self
    }

    /// Assert that the form starts with `value` in the field `name`: the record's value on an
    /// edit page, or the field's default on a create page.
    #[track_caller]
    pub fn assert_value(&self, name: &str, value: impl Into<Value>) -> &Self {
        let expected = value.into();
        let actual = self.prop("record").get(name).cloned().unwrap_or(Value::Null);
        assert!(
            actual == expected || text(&actual) == text(&expected),
            "expected the field `{name}` to start with {expected}, but it has {actual}"
        );
        self
    }
}

/// A record's view page.
pub struct RecordPage {
    response: TestResponse,
    props: Map<String, Value>,
}

impl RecordPage {
    #[track_caller]
    fn new(response: TestResponse) -> Self {
        let props = page_props(&response);
        Self { response, props }
    }

    /// The response, for other assertions.
    pub fn response(&self) -> &TestResponse {
        &self.response
    }

    fn prop(&self, key: &str) -> &Value {
        self.props.get(key).unwrap_or(&Value::Null)
    }

    /// The record the page shows.
    pub fn record(&self) -> Map<String, Value> {
        self.prop("record").as_object().cloned().unwrap_or_default()
    }

    /// Assert that the record's `name` is `value`.
    #[track_caller]
    pub fn assert_sees(&self, name: &str, value: impl Into<Value>) -> &Self {
        let expected = value.into();
        let actual = self.record().get(name).cloned().unwrap_or(Value::Null);
        assert!(
            actual == expected || text(&actual) == text(&expected),
            "expected the record's `{name}` to be {expected}, but it is {actual}"
        );
        self
    }

    /// Assert that the page offers the action `name`.
    #[track_caller]
    pub fn assert_action_exists(&self, name: &str) -> &Self {
        let names: Vec<&str> = self
            .prop("actions")
            .as_array()
            .map(|actions| actions.iter().filter_map(|action| action["name"].as_str()).collect())
            .unwrap_or_default();
        assert!(
            names.contains(&name),
            "expected the page to offer the `{name}` action; it offers {names:?}"
        );
        self
    }
}

/// What a form, delete, or action answered.
pub struct Saved(TestResponse);

impl Saved {
    /// The response, for other assertions.
    pub fn response(&self) -> &TestResponse {
        &self.0
    }

    fn errors(&self) -> Map<String, Value> {
        if self.0.status().as_u16() != 422 {
            return Map::new();
        }
        serde_json::from_str::<Value>(&self.0.text())
            .ok()
            .and_then(|body| body["errors"].as_object().cloned())
            .unwrap_or_default()
    }

    /// Assert that it worked: the panel redirected, with no validation errors.
    #[track_caller]
    pub fn assert_saved(&self) -> &Self {
        let status = self.0.status();
        assert!(
            status.is_redirection() || status.is_success(),
            "expected it to save, but it answered {status}: {}",
            self.0.text()
        );
        self
    }

    /// Assert that it failed validation on each of `fields`.
    #[track_caller]
    pub fn assert_errors<'f>(&self, fields: impl IntoIterator<Item = &'f str>) -> &Self {
        let errors = self.errors();
        assert!(
            !errors.is_empty(),
            "expected validation errors, but it answered {}",
            self.0.status()
        );
        for field in fields {
            assert!(
                errors.contains_key(field),
                "expected an error on `{field}`; the errors are {errors:?}"
            );
        }
        self
    }

    /// Assert that the panel didn't allow it.
    #[track_caller]
    pub fn assert_forbidden(&self) -> &Self {
        self.0.assert_status(403);
        self
    }

    /// Assert that the panel found no such record, or no such action.
    #[track_caller]
    pub fn assert_not_found(&self) -> &Self {
        self.0.assert_status(404);
        self
    }

    /// Assert that it redirected to `url`.
    #[track_caller]
    pub fn assert_redirect_to(&self, url: &str) -> &Self {
        self.0.assert_redirect_to(url);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_are_found_inside_layouts() {
        let form = json!({
            "columns": 2,
            "fields": [
                { "name": "details", "kind": "section", "schema": [
                    { "name": "name", "kind": "text", "required": true },
                    { "name": "tabs", "kind": "tabs", "schema": [{ "name": "sku", "kind": "text" }] },
                ] },
                { "name": "price", "kind": "text" },
            ],
        });
        let mut found = Vec::new();
        fields(&form, &mut found);
        let names: Vec<&str> = found.iter().filter_map(|field| field["name"].as_str()).collect();
        assert_eq!(names, ["details", "name", "tabs", "sku", "price"]);
    }

    #[test]
    fn query_values_are_encoded() {
        assert_eq!(encode("filters[status]"), "filters%5Bstatus%5D");
        assert_eq!(encode("desk mat"), "desk%20mat");
        assert_eq!(text(&json!(4.5)), "4.5");
        assert_eq!(text(&Value::Null), "");
    }
}
