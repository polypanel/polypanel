//! How resources are arranged: clusters of resources and pages under one navigation item, links
//! between a record's pages, resources nested under a parent record, pages of a record's related
//! records, and relation managers grouped under one tab.
//!
//! ```ignore
//! Panel::make()
//!     .cluster(Cluster::make("catalog").icon("squares-2x2").navigation_group("Shop"))
//!     .resource(CategoryResource)   // fn cluster(&self) -> Option<&str> { Some("catalog") }
//!     .resource(CustomerResource)   // fn record_sub_navigation(&self) -> Vec<RecordPage>
//!     .resource(AddressResource)    // fn parent(&self) -> Option<ParentResource>
//! ```

use laravel::db::Values;
use laravel::http::{Middleware, Next, Response};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::auth::Viewer;
use crate::handlers::{self, deny, permissions};
use crate::panel::{CurrentPanel, Panel};
use crate::params::Params;
use crate::record::{self, Record};
use crate::resource::Resource;

/// Resources and pages that share one navigation item and a sub-navigation of their own, served
/// under the cluster's URL, as `/admin/catalog/categories`. Add it with
/// [`PanelBuilder::cluster`](crate::PanelBuilder::cluster), then return its slug from
/// [`Resource::cluster`] or [`CustomPage::cluster`](crate::pages::CustomPage::cluster).
#[derive(Clone, Debug)]
pub struct Cluster {
    pub(crate) slug: String,
    pub(crate) label: String,
    pub(crate) icon: String,
    pub(crate) group: Option<String>,
    pub(crate) sort: i32,
}

impl Cluster {
    /// A cluster at `/{panel}/{slug}`, labelled like its slug: `catalog` → "Catalog".
    pub fn make(slug: impl Into<String>) -> Self {
        let slug = slug.into();
        Self {
            label: crate::headline(&slug),
            slug,
            icon: "squares-2x2".into(),
            group: None,
            sort: 0,
        }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// A Heroicons outline name.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = icon.into();
        self
    }

    #[must_use]
    pub fn navigation_group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    #[must_use]
    pub fn navigation_sort(mut self, sort: i32) -> Self {
        self.sort = sort;
        self
    }

    pub fn slug(&self) -> &str {
        &self.slug
    }
}

/// Relation managers shown together under one tab, from [`Resource::relation_groups`].
#[derive(Clone, Debug)]
pub struct RelationGroup {
    label: String,
    icon: Option<String>,
    managers: Vec<String>,
}

impl RelationGroup {
    /// A tab labelled `label` with the relation managers named `managers`, by their
    /// [`relationship`](crate::RelationManager::relationship), in that order.
    pub fn make<M: Into<String>>(label: impl Into<String>, managers: impl IntoIterator<Item = M>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            managers: managers.into_iter().map(Into::into).collect(),
        }
    }

    /// A Heroicons outline name, shown in the tab.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

/// The resource a nested resource's records belong to, from [`Resource::parent`].
#[derive(Clone, Debug)]
pub struct ParentResource {
    resource: String,
    foreign_key: String,
}

impl ParentResource {
    /// Records owned by records of the resource with the slug `resource`, through their
    /// `foreign_key` column, such as `ParentResource::make("customers", "customer_id")`.
    pub fn make(resource: impl Into<String>, foreign_key: impl Into<String>) -> Self {
        Self {
            resource: resource.into(),
            foreign_key: foreign_key.into(),
        }
    }

    /// The parent resource's slug.
    pub fn resource(&self) -> &str {
        &self.resource
    }

    pub fn foreign_key(&self) -> &str {
        &self.foreign_key
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Target {
    View,
    Edit,
    Related(String),
    Nested(String),
}

/// A link in a record's sub-navigation, from [`Resource::record_sub_navigation`].
#[derive(Clone, Debug)]
pub struct RecordPage {
    target: Target,
    label: Option<String>,
    icon: Option<String>,
}

impl RecordPage {
    fn make(target: Target) -> Self {
        Self {
            target,
            label: None,
            icon: None,
        }
    }

    /// The record's view page.
    pub fn view() -> Self {
        Self::make(Target::View)
    }

    /// The record's edit page.
    pub fn edit() -> Self {
        Self::make(Target::Edit)
    }

    /// A page with one of the record's [relation managers](Resource::relation_managers), by its
    /// [`relationship`](crate::RelationManager::relationship), at `/{record}/related/{name}`.
    pub fn related(relationship: impl Into<String>) -> Self {
        Self::make(Target::Related(relationship.into()))
    }

    /// The records of a [nested resource](Resource::parent) under this record, by its slug.
    pub fn nested(resource: impl Into<String>) -> Self {
        Self::make(Target::Nested(resource.into()))
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// A Heroicons outline name.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

/// The context key that holds the request's cluster.
const CLUSTER: &str = "polypanel.cluster";
/// The context key that holds the parent record of a nested resource's request.
const NESTING: &str = "polypanel.nesting";
/// The route parameter that holds the parent record's key in a nested resource's URLs.
pub(crate) const PARENT: &str = "polypanel_parent";

/// The parent record a nested resource's request is under.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Nesting {
    /// The parent resource's slug, and its record's key and row.
    pub parent: String,
    pub key: String,
    pub record: Map<String, Value>,
    /// The nested resource's slug and table, and its column that holds the parent's key.
    pub child: String,
    pub table: String,
    pub foreign_key: String,
}

impl Nesting {
    fn key_value(&self) -> laravel::db::Value<'static> {
        record::key_from_str(&self.key)
    }
}

/// The cluster of the request's URL.
pub(crate) fn cluster() -> Option<String> {
    laravel::context::get_hidden(CLUSTER)
}

/// The parent record of the request's nested resource.
pub(crate) fn nesting() -> Option<Nesting> {
    laravel::context::get_hidden(NESTING)
}

/// `builder` narrowed to the parent record's rows, when `table` is the request's nested table.
pub(crate) fn scope(builder: laravel::db::Builder, table: &str) -> laravel::db::Builder {
    match nesting() {
        Some(nesting) if nesting.table == table => {
            builder.filter(laravel::db::col(format!("{table}.{}", nesting.foreign_key)).eq(nesting.key_value()))
        }
        _ => builder,
    }
}

/// `values` with the parent record's key, when `table` is the request's nested table.
pub(crate) fn owned(values: Values, table: &str) -> Values {
    match nesting() {
        Some(nesting) if nesting.table == table => values.set(nesting.foreign_key.as_str(), nesting.key_value()),
        _ => values,
    }
}

/// Whether the request's URL is where `resource` is served: under its cluster, or under its
/// parent record.
pub(crate) fn serves(resource: &dyn Resource) -> bool {
    match (resource.parent(), nesting()) {
        (Some(_), Some(nesting)) => nesting.child == resource.slug(),
        (None, None) => resource.cluster().map(str::to_owned) == cluster(),
        _ => false,
    }
}

/// Marks the requests under a cluster's URL.
pub(crate) struct ClusterScope {
    pub slug: String,
}

impl Middleware for ClusterScope {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        laravel::context::add_hidden(CLUSTER, &self.slug);
        Ok(next.run(request).await)
    }
}

/// Loads the parent record of a nested resource's URL, answering `404` when there's none (in the
/// tenant, for a tenant panel) and `403` when the user may not view it.
pub(crate) struct NestedScope {
    pub panel: Panel,
    pub child: String,
}

impl Middleware for NestedScope {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let child = self.panel.resource(&self.child).or_abort(404)?.clone();
        let parent_of = child.parent().or_abort(404)?;
        let parent = self.panel.resource(parent_of.resource()).or_abort(404)?.clone();
        let key = request
            .current_route()
            .and_then(|route| route.param(PARENT))
            .or_abort(404)?
            .to_owned();
        let viewer = self.panel.viewer(&request).await?;
        let found = handlers::find_record(parent.as_ref(), &key).await?;
        deny(parent.can_view(&viewer, &found.0))?;
        let nesting = Nesting {
            parent: parent.slug(),
            key,
            record: found.0,
            child: child.slug(),
            table: child.model_table().to_owned(),
            foreign_key: parent_of.foreign_key().to_owned(),
        };
        if let Some(cluster) = parent.cluster() {
            laravel::context::add_hidden(CLUSTER, cluster);
        }
        laravel::context::add_hidden(NESTING, &nesting);
        Ok(next.run(request).await)
    }
}

/// The path prefixes of a panel's clusters and nested resources, after the panel's (and the
/// tenant's) path, for its routes.
pub(crate) fn prefixes(panel: &Panel) -> (Vec<String>, Vec<(String, String)>) {
    let clusters = panel.clusters().iter().map(|cluster| cluster.slug.clone()).collect();
    let nested = panel
        .resources()
        .iter()
        .filter_map(|resource| {
            let parent = panel.resource(resource.parent()?.resource())?;
            let mut prefix = String::new();
            if let Some(cluster) = parent.cluster() {
                prefix.push('/');
                prefix.push_str(cluster);
            }
            let slug = resource.slug();
            prefix.push_str(&format!("/{}/{{{PARENT}}}/{slug}", parent.slug()));
            Some((prefix, slug))
        })
        .collect();
    (clusters, nested)
}

/// The URL segments before `slug`'s own: its cluster's, or its parent record's.
pub(crate) fn segments_before(panel: &Panel, slug: &str) -> Vec<String> {
    if let Some(resource) = panel.resource(slug) {
        if let Some(parent) = resource.parent() {
            return match nesting() {
                Some(nesting) if nesting.parent == parent.resource() => {
                    let mut segments = segments_before(panel, &nesting.parent);
                    segments.push(nesting.parent);
                    segments.push(nesting.key);
                    segments
                }
                _ => Vec::new(),
            };
        }
        return resource
            .cluster()
            .map(|cluster| vec![cluster.to_owned()])
            .unwrap_or_default();
    }
    panel
        .page(slug)
        .and_then(|page| page.cluster())
        .map(|cluster| vec![cluster.to_owned()])
        .unwrap_or_default()
}

/// `GET /{panel}/{cluster}`: the cluster's first resource or page the user may open.
pub async fn cluster_index(panel: CurrentPanel, request: Request) -> laravel::Result<Redirect> {
    let slug = request.path().rsplit('/').next().unwrap_or_default().to_owned();
    let viewer = panel.viewer(&request).await?;
    let first = members(&panel, &slug, &viewer).into_iter().next().or_abort(403)?;
    Ok(Redirect::to(first["url"].as_str().unwrap_or_default()))
}

/// The resources and pages of the cluster `slug` that `viewer` may open, in navigation order,
/// as sub-navigation items.
pub(crate) fn members(panel: &Panel, slug: &str, viewer: &Viewer) -> Vec<Value> {
    let mut items: Vec<(i32, Value)> = Vec::new();
    for resource in panel.resources() {
        if resource.cluster() == Some(slug) && resource.parent().is_none() && resource.can_view_any(viewer) {
            let resource_slug = resource.slug();
            items.push((
                resource.navigation_sort(),
                json!({
                    "slug": resource_slug,
                    "label": resource.plural_model_label(),
                    "icon": resource.navigation_icon(),
                    "url": panel.url(&[&resource_slug]),
                }),
            ));
        }
    }
    for page in panel.pages() {
        if page.cluster() == Some(slug) && page.can_access(viewer) {
            items.push((
                page.navigation_sort(),
                json!({
                    "slug": page.slug(),
                    "label": page.title(),
                    "icon": page.navigation_icon(),
                    "url": panel.url(&[page.slug()]),
                }),
            ));
        }
    }
    items.sort_by_key(|(sort, _)| *sort);
    items.into_iter().map(|(_, item)| item).collect()
}

/// The links beside a record's pages: `resource`'s record sub-navigation for `record`, with the
/// page `active` (`view`, `edit`, `related:{name}`, or `nested:{slug}`) marked. On a nested
/// resource's pages, its parent record's, with the nested resource marked.
pub(crate) fn sub_navigation(
    panel: &Panel,
    resource: &dyn Resource,
    viewer: &Viewer,
    record: Option<(&Map<String, Value>, &str)>,
    active: &str,
) -> Vec<Value> {
    if let Some(nesting) = nesting()
        && let Some(parent) = panel.resource(&nesting.parent)
    {
        let active = format!("nested:{}", nesting.child);
        let base = panel.url(&[&nesting.parent, &nesting.key]);
        return links(panel, parent.as_ref(), viewer, &nesting.record, &base, &active);
    }
    match record {
        Some((record, id)) => {
            let base = panel.url(&[&resource.slug(), id]);
            links(panel, resource, viewer, record, &base, active)
        }
        None => Vec::new(),
    }
}

fn links(
    panel: &Panel,
    resource: &dyn Resource,
    viewer: &Viewer,
    record: &Map<String, Value>,
    base: &str,
    active: &str,
) -> Vec<Value> {
    let can = permissions(resource, viewer, Some(record));
    let managers = resource.relation_managers();
    resource
        .record_sub_navigation()
        .into_iter()
        .filter_map(|page| {
            let (key, label, icon, url) = match &page.target {
                Target::View if can["view"] == true => ("view".to_owned(), "View".to_owned(), "eye", base.to_owned()),
                Target::Edit if can["edit"] == true && !resource.simple() => (
                    "edit".to_owned(),
                    "Edit".to_owned(),
                    "pencil-square",
                    format!("{base}/edit"),
                ),
                Target::Related(name) if can["view"] == true => {
                    let manager = managers.iter().find(|manager| manager.relationship() == name)?;
                    (
                        format!("related:{name}"),
                        manager.title(),
                        "rectangle-stack",
                        format!("{base}/related/{name}"),
                    )
                }
                Target::Nested(slug) => {
                    let child = panel.resource(slug)?;
                    if child.parent().is_none_or(|parent| parent.resource() != resource.slug())
                        || !child.can_view_any(viewer)
                    {
                        return None;
                    }
                    (
                        format!("nested:{slug}"),
                        child.plural_model_label(),
                        child.navigation_icon(),
                        format!("{base}/{slug}"),
                    )
                }
                _ => return None,
            };
            Some(json!({
                "label": page.label.clone().unwrap_or(label),
                "icon": page.icon.clone().unwrap_or_else(|| icon.to_owned()),
                "url": url,
                "active": key == active,
            }))
        })
        .collect()
}

/// The breadcrumbs before a resource's own: its cluster's, or its parent resource's and record's.
pub(crate) fn breadcrumbs(panel: &Panel, resource: &dyn Resource) -> Vec<Value> {
    if let Some(nesting) = nesting()
        && nesting.child == resource.slug()
        && let Some(parent) = panel.resource(&nesting.parent)
    {
        let mut crumbs = breadcrumbs(panel, parent.as_ref());
        let list = panel.url(&[&nesting.parent]);
        let view = panel.url(&[&nesting.parent, &nesting.key]);
        crumbs.push(json!({ "label": parent.plural_model_label(), "url": list }));
        let title = parent
            .record_title_attribute()
            .and_then(|attribute| nesting.record.get(attribute))
            .and_then(|value| match value {
                Value::Null => None,
                Value::String(text) => Some(text.clone()),
                other => Some(other.to_string()),
            })
            .unwrap_or_else(|| format!("{} #{}", parent.model_label(), nesting.key));
        crumbs.push(json!({ "label": title, "url": view }));
        return crumbs;
    }
    resource
        .cluster()
        .and_then(|slug| panel.cluster(slug))
        .map(|cluster| vec![json!({ "label": cluster.label, "url": panel.url(&[&cluster.slug]) })])
        .unwrap_or_default()
}

/// The resource's relation groups, with only the relation managers it has.
pub(crate) fn relation_groups(resource: &dyn Resource) -> Value {
    let names: Vec<String> = resource
        .relation_managers()
        .iter()
        .map(|manager| manager.relationship().to_owned())
        .collect();
    resource
        .relation_groups()
        .into_iter()
        .filter_map(|group| {
            let managers: Vec<&String> = group.managers.iter().filter(|name| names.contains(name)).collect();
            (!managers.is_empty()).then(|| json!({ "label": group.label, "icon": group.icon, "managers": managers }))
        })
        .collect()
}

/// `GET /{panel}/{resource}/{record}/related/{relation}`: a page with one of the record's relation
/// managers, beside the record's sub-navigation.
pub async fn manage_related(
    panel: CurrentPanel,
    Params((slug, id, relationship)): Params<(String, String, String)>,
    request: Request,
) -> laravel::Result<Page> {
    let resource = handlers::find(&panel, &slug)?;
    let viewer = panel.viewer(&request).await?;
    let record: Record = handlers::find_record(resource.as_ref(), &id).await?;
    let can = permissions(resource.as_ref(), &viewer, Some(&record.0));
    deny(can["view"] == true)?;
    let editable = can["edit"] == true;
    let manager = crate::relation_managers::props(&panel, resource.as_ref(), &viewer, &record, &id, editable)
        .await?
        .into_iter()
        .find(|manager| manager["name"] == relationship.as_str())
        .or_abort(404)?;
    let title = handlers::record_title(resource.as_ref(), &record);
    let active = format!("related:{relationship}");
    Ok(inertia::render(
        "PolyPanel/ManageRelatedRecords",
        props! {
            panel => panel.shell(Some(&slug), &viewer).await?,
            resource => handlers::resource_props(&panel, resource.as_ref(), &viewer, Some(&record.0)),
            record => record.0.clone(),
            recordTitle => title,
            recordUrl => panel.url(&[&slug, &id]),
            relationManager => manager,
            subNavigation => sub_navigation(&panel, resource.as_ref(), &viewer, Some((&record.0, &id)), &active),
        },
    ))
}

#[cfg(test)]
mod tests {
    use crate::prelude::*;

    struct Posts(Option<&'static str>);

    impl Resource for Posts {
        fn model_table(&self) -> &str {
            "posts"
        }

        fn cluster(&self) -> Option<&str> {
            self.0
        }

        fn form(&self, form: Form) -> Form {
            form.schema([TextInput::make("title")])
        }

        fn table(&self, table: Table) -> Table {
            table.columns([TextColumn::make("title")])
        }
    }

    struct Comments(&'static str);

    impl Resource for Comments {
        fn model_table(&self) -> &str {
            "comments"
        }

        fn parent(&self) -> Option<ParentResource> {
            Some(ParentResource::make(self.0, "post_id"))
        }

        fn form(&self, form: Form) -> Form {
            form.schema([TextInput::make("body")])
        }

        fn table(&self, table: Table) -> Table {
            table.columns([TextColumn::make("body")])
        }
    }

    #[test]
    fn clustered_and_nested_resources_get_their_prefixes() {
        let panel = Panel::make()
            .cluster(Cluster::make("blog"))
            .resource(Posts(Some("blog")))
            .resource(Comments("posts"))
            .build();
        assert_eq!(panel.url(&["posts", "7"]), "/admin/blog/posts/7");
        assert_eq!(panel.cluster("blog").unwrap().label, "Blog");
        let (clusters, nested) = super::prefixes(&panel);
        assert_eq!(clusters, ["blog"]);
        assert_eq!(
            nested,
            [(
                "/blog/posts/{polypanel_parent}/comments".to_owned(),
                "comments".to_owned()
            )]
        );
    }

    #[test]
    #[should_panic(expected = "the resource `posts` is in the cluster `blog`")]
    fn a_missing_cluster_panics() {
        let _ = Panel::make().resource(Posts(Some("blog"))).build();
    }

    #[test]
    #[should_panic(expected = "the resource `comments` is nested under `articles`")]
    fn a_missing_parent_panics() {
        let _ = Panel::make()
            .resource(Posts(None))
            .resource(Comments("articles"))
            .build();
    }
}
