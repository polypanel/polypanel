//! # PolyPanel
//!
//! Filament-style admin panels for [Laravel for Rust](https://github.com/laravel/rust): declare a
//! resource's form and table in Rust, and PolyPanel serves its list, create, and edit pages through
//! Inertia, rendered by the `@polypanel/react` components.
//!
//! ```ignore
//! use polypanel::prelude::*;
//!
//! Application::configure().with_providers(|providers| {
//!     providers.add(PolyPanelServiceProvider::new(
//!         Panel::make().path("/admin").brand_name("Acme").resource(ProductResource).build(),
//!     ));
//! })
//! ```

mod accounts;
pub mod actions;
pub mod auth;
pub mod builder;
pub mod columns;
pub mod commands;
pub mod dynamic;
pub mod engine;
pub mod exports;
pub mod forms;
pub mod handlers;
pub mod has_one;
pub mod i18n;
pub mod imports;
pub mod infolists;
pub mod logic;
mod login;
pub mod mfa;
pub mod notifications;
pub mod options;
pub mod pages;
pub mod panel;
pub mod params;
pub mod pivots;
pub mod plugins;
mod query;
pub mod query_builder;
pub mod record;
pub mod relation_managers;
pub mod relationships;
pub mod render_hooks;
mod replicate;
pub mod resource;
pub mod structure;
pub mod tables;
pub mod tenancy;
pub mod testing;
pub mod uploads;
pub mod widgets;
mod wizard;

use laravel::auth::Authenticate;
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::routing::Router;

pub use accounts::EmailChangeEmail;
pub use panel::{CurrentPanel, Panel, PanelBuilder, Panels};
pub use resource::Resource;
pub use structure::{Cluster, ParentResource, RecordPage, RelationGroup};

/// Everything a resource file needs, in one import.
pub mod prelude {
    pub use crate::PolyPanelServiceProvider;
    pub use crate::actions::{Action, ActionContext, ActionGroup};
    pub use crate::auth::{HookFuture, Viewer};
    pub use crate::dynamic::{DynamicModuleResolver, DynamicQuery, DynamicRecordStore, SchemaValidatorNormalizer};
    pub use crate::engine::{
        CompileReport, DatabaseDriver, JsonDirectoryScanner, MemoryDriver, PanelResourceScanner, PutOutcome, PutStatus,
        SchemaDriver, SchemaEngine, SchemaFilter, SchemaLinter, SchemaRecord, SchemaScanner,
    };
    pub use crate::forms::{
        Block, Builder, Callout, Checkbox, CheckboxList, CodeEditor, ColorPicker, CustomField, DatePicker,
        DateTimePicker, EmptyState, Field, FieldKind, Fieldset, FileUpload, Flex, Form, FormState, Grid, Hidden, Html,
        Image, KeyValue, MarkdownEditor, MorphToSelect, MorphType, OneTimeCodeInput, Placeholder, Radio, Repeater,
        RichEditor, Section, Select, Slider, Step, Tab, TableSelect, Tabs, TagsInput, Text, TextInput,
        TextInputExt as _, Textarea, TimePicker, Toggle, ToggleButtons, Wizard,
    };
    pub use crate::imports::{ImportColumn, Importer};
    pub use crate::infolists::{
        CodeEntry, ColorEntry, CustomEntry, Entry, FileEntry, IconEntry, ImageEntry, Infolist, KeyValueEntry,
        RelationTable, RepeatableEntry, TextEntry,
    };
    pub use crate::logic::DeclarativeLogic;
    pub use crate::pages::{CustomPage, NavigationItem, PropsFuture, UserMenuItem};
    pub use crate::panel::{CurrentPanel, Panel, PanelBuilder, Panels};
    pub use crate::plugins::Plugin;
    pub use crate::query_builder::{
        BooleanConstraint, DateConstraint, NumberConstraint, QueryBuilder, RelationshipConstraint, SelectConstraint,
        TextConstraint,
    };
    pub use crate::relation_managers::RelationManager;
    pub use crate::relationships::BelongsTo;
    pub use crate::render_hooks::{HookComponent, RenderHook};
    pub use crate::resource::{BadgeFuture, Resource};
    pub use crate::structure::{Cluster, ParentResource, RecordPage, RelationGroup};
    pub use crate::tables::{
        Alignment, Breakpoint, CheckboxColumn, ColorColumn, Column, CustomColumn, DateFilter, Filter, FilterData,
        Group, IconColumn, ImageColumn, SelectColumn, SelectFilter, Split, Stack, Summary, Table, TableLayout,
        TernaryFilter, TextColumn, TextInputColumn, ToggleColumn,
    };
    pub use crate::tenancy::{
        DatabaseUrlColumnResolver, SubscribedFuture, Tenancy, TenancyMode, Tenant, TenantBilling,
        TenantDatabaseResolver,
    };
    pub use crate::widgets::{Chart, ChartType, CustomWidget, Stat, TableWidget, Widget, WidgetContext};
}

/// Serves panels: registers each one's routes, and PolyPanel's commands.
///
/// ```ignore
/// providers.add(PolyPanelServiceProvider::new(admin::panel()).panel(shop::panel()));
/// ```
///
/// Handlers find the panel a request is for with [`CurrentPanel`](panel::CurrentPanel), and every
/// panel with `Inject<Panels>`. `Inject<Panel>` is the first panel.
pub struct PolyPanelServiceProvider {
    panels: Vec<Panel>,
}

impl PolyPanelServiceProvider {
    pub fn new(panel: Panel) -> Self {
        Self { panels: vec![panel] }
    }

    /// Serve another panel. Each panel needs its own id and path.
    #[must_use]
    pub fn panel(mut self, panel: Panel) -> Self {
        self.panels.push(panel);
        self
    }
}

impl ServiceProvider for PolyPanelServiceProvider {
    fn register(&self, app: &mut Registrar) {
        for (index, panel) in self.panels.iter().enumerate() {
            for other in &self.panels[..index] {
                assert!(other.id() != panel.id(), "two panels have the id `{}`", panel.id());
                assert!(
                    other.path() != panel.path(),
                    "two panels have the path `{}`",
                    panel.path()
                );
            }
        }
        app.instance(self.panels[0].clone());
        app.instance(panel::Panels::new(self.panels.clone()));
        commands::register(app.commands());
        // Each plugin's migrations, once, however many panels took it.
        let mut migrated: Vec<&str> = Vec::new();
        for plugin in self.panels.iter().flat_map(|panel| panel.plugins()) {
            if migrated.contains(&plugin.id()) {
                continue;
            }
            migrated.push(plugin.id());
            if let Some(migrations) = plugin.migrations() {
                app.migrations().add(migrations);
            }
        }
        for panel in &self.panels {
            serve(app, panel.clone());
        }
    }
}

/// Register `panel`'s routes.
fn serve(app: &mut Registrar, panel: Panel) {
    {
        app.routing().web(move |route| {
            let path = panel.path().to_owned();
            let access = || accounts::PanelAccess { panel: panel.clone() };
            route.prefix(&path).group(|anyone| {
                anyone.post("/locale", handlers::switch_locale);
                for routes in panel.public_routes() {
                    routes(anyone);
                }
            });
            // PolyPanel's routes, then the application's and plugins' own.
            let routes = |route: &mut Router| {
                routes(route);
                // Clusters' resources and pages under the cluster's path, and nested resources
                // under their parent record's.
                let (clusters, nested) = structure::prefixes(&panel);
                for slug in clusters {
                    route.get(&format!("/{slug}"), structure::cluster_index);
                    route
                        .prefix(&format!("/{slug}"))
                        .middleware(structure::ClusterScope { slug: slug.clone() })
                        .group(|clustered| resource_routes(clustered, "/{resource}"));
                }
                for (prefix, child) in nested {
                    route
                        .prefix(&prefix)
                        .middleware(structure::NestedScope {
                            panel: panel.clone(),
                            child,
                        })
                        .group(|nested| resource_routes(nested, ""));
                }
                for extra in panel.extra_routes() {
                    extra(route);
                }
            };
            match panel.login_routes().copied() {
                Some(login_routes) => {
                    let guard = || login::PanelAuthenticate {
                        login_url: panel.url(&["login"]),
                        while_challenged: false,
                    };
                    route.prefix(&path).group(login_routes.guest);
                    if panel.has_registration() {
                        route.prefix(&path).group(login_routes.registration);
                    }
                    if panel.has_password_reset() {
                        route.prefix(&path).group(login_routes.password_reset);
                    }
                    route
                        .prefix(&path)
                        .middleware(login::PanelAuthenticate {
                            login_url: panel.url(&["login"]),
                            while_challenged: true,
                        })
                        .group(login_routes.account);
                    if panel.has_email_verification() {
                        route
                            .prefix(&path)
                            .middleware(guard())
                            .group(login_routes.email_verification);
                    }
                    let verified = || accounts::PanelVerified { panel: panel.clone() };
                    let verify = panel.has_email_verification();
                    let email_change = panel.has_email_change_verification();
                    let email_change_route = move |member: &mut Router| {
                        if email_change {
                            member.get("/profile/email/{id}/{email}/{hash}", accounts::change_email);
                        }
                    };
                    let app_authentication = || mfa::RequireAppAuthentication { panel: panel.clone() };
                    // The routes for members: behind the login, the email verification, and
                    // `can_access`, and inside a tenant for a tenant panel.
                    macro_rules! members {
                        ($prefix:expr, $group:expr $(, $extra:expr)*) => {
                            if verify {
                                route
                                    .prefix($prefix)
                                    .middleware(guard())
                                    .middleware(verified())
                                    .middleware(access())
                                    .middleware(app_authentication())
                                    $(.middleware($extra))*
                                    .group($group);
                            } else {
                                route
                                    .prefix($prefix)
                                    .middleware(guard())
                                    .middleware(access())
                                    .middleware(app_authentication())
                                    $(.middleware($extra))*
                                    .group($group);
                            }
                        };
                    }
                    if let Some(tenancy) = panel.tenancy() {
                        let (registration, profile) = (tenancy.has_registration(), tenancy.has_profile());
                        // The profile is the user's, in no tenant; the panel's path goes to one.
                        members!(&path, |member: &mut Router| {
                            (login_routes.member)(member);
                            email_change_route(member);
                            member.get("/", tenancy::choose);
                            if registration {
                                let register = format!("/{}/register", tenancy::REGISTER);
                                member.get(&register, tenancy::show_register);
                                member.post(&register, tenancy::register);
                            }
                        });
                        let scoped = format!("{path}/{{{}}}", params::TENANT);
                        members!(
                            &scoped,
                            |member: &mut Router| {
                                if profile {
                                    let page = format!("/{}", tenancy::PROFILE);
                                    member.get(&page, tenancy::show_profile);
                                    member.put(&page, tenancy::update_profile);
                                }
                                routes(member);
                            },
                            tenancy::TenantScope { panel: panel.clone() }
                        );
                    } else {
                        members!(&path, |member: &mut Router| {
                            (login_routes.member)(member);
                            email_change_route(member);
                            routes(member);
                        });
                    }
                }
                None if panel.requires_authentication() => route
                    .prefix(&path)
                    .middleware(Authenticate)
                    .middleware(access())
                    .group(routes),
                None => route.prefix(&path).middleware(access()).group(routes),
            }
        });
    }
}

fn routes(route: &mut Router) {
    route.get("/", handlers::dashboard);
    route.get("/search", handlers::global_search);
    route.get("/widgets/{widget}", handlers::widget);
    route.get("/imports/{import}/failed-rows", imports::failed_rows);
    route.get("/exports/{export}/download", exports::download);
    route.get("/notifications", notifications::index);
    route.delete("/notifications", notifications::clear);
    route.get("/notifications/unread", notifications::unread);
    route.get("/notifications/stream", notifications::stream);
    route.post("/notifications/read-all", notifications::mark_all_read);
    route.post("/notifications/{notification}/read", notifications::mark_read);
    route.post("/notifications/{notification}/unread", notifications::mark_unread);
    route.delete("/notifications/{notification}", notifications::destroy);
    route.get("/builder", builder::index);
    route.post("/builder/modules", builder::store);
    route.get("/builder/modules/{schemaKey}", builder::show);
    route.post("/builder/modules/{schemaKey}/publish", builder::publish);
    route.post("/builder/modules/{schemaKey}/rollback", builder::rollback);
    route.post("/builder/modules/{schemaKey}/preview", builder::preview);
    route.delete("/builder/modules/{schemaKey}", builder::destroy);
    resource_routes(route, "/{resource}");
}

/// A resource's routes, after `base`: `/{resource}`, or nothing under a nested resource's path,
/// which names the resource.
fn resource_routes(route: &mut Router, base: &str) {
    route.get(&format!("{base}/"), handlers::index);
    route.post(&format!("{base}/"), handlers::store);
    route.get(&format!("{base}/create"), handlers::create);
    route.get(&format!("{base}/export"), handlers::export);
    route.post(&format!("{base}/export"), exports::store);
    route.post(&format!("{base}/import"), imports::store);
    route.get(&format!("{base}/import/example"), imports::example);
    route.post(&format!("{base}/bulk-delete"), handlers::bulk_destroy);
    route.post(&format!("{base}/reorder"), handlers::reorder);
    route.post(&format!("{base}/form-state"), handlers::form_state);
    route.post(&format!("{base}/upload"), uploads::upload);
    route.get(&format!("{base}/options/{{field}}"), options::index);
    route.post(&format!("{base}/options/{{field}}"), options::store);
    route.post(&format!("{base}/bulk-restore"), handlers::bulk_restore);
    route.post(&format!("{base}/bulk-force-delete"), handlers::bulk_force_destroy);
    route.post(&format!("{base}/{{record}}/restore"), handlers::restore);
    route.patch(&format!("{base}/{{record}}/columns/{{column}}"), columns::update);
    route.get(
        &format!("{base}/{{record}}/relations/{{relation}}"),
        relation_managers::index,
    );
    route.post(
        &format!("{base}/{{record}}/relations/{{relation}}"),
        relation_managers::store,
    );
    route.post(
        &format!("{base}/{{record}}/relations/{{relation}}/upload"),
        relation_managers::upload,
    );
    route.post(
        &format!("{base}/{{record}}/relations/{{relation}}/form-state"),
        relation_managers::form_state,
    );
    route.get(
        &format!("{base}/{{record}}/relations/{{relation}}/attachable"),
        relation_managers::attachable,
    );
    route.post(
        &format!("{base}/{{record}}/relations/{{relation}}/attach"),
        relation_managers::attach,
    );
    route.post(
        &format!("{base}/{{record}}/relations/{{relation}}/detach"),
        relation_managers::detach,
    );
    route.post(
        &format!("{base}/{{record}}/relations/{{relation}}/associate"),
        relation_managers::associate,
    );
    route.post(
        &format!("{base}/{{record}}/relations/{{relation}}/dissociate"),
        relation_managers::dissociate,
    );
    route.get(
        &format!("{base}/{{record}}/relations/{{relation}}/options/{{field}}"),
        relation_managers::options,
    );
    route.post(
        &format!("{base}/{{record}}/relations/{{relation}}/options/{{field}}"),
        relation_managers::create_option,
    );
    route.get(
        &format!("{base}/{{record}}/relations/{{relation}}/{{related}}"),
        relation_managers::show,
    );
    route.put(
        &format!("{base}/{{record}}/relations/{{relation}}/{{related}}"),
        relation_managers::update,
    );
    route.delete(
        &format!("{base}/{{record}}/relations/{{relation}}/{{related}}"),
        relation_managers::destroy,
    );
    route.delete(&format!("{base}/{{record}}/force"), handlers::force_destroy);
    route.post(&format!("{base}/actions/{{scope}}/{{action}}"), handlers::run_action);
    route.post(
        &format!("{base}/actions/{{scope}}/{{action}}/upload"),
        uploads::upload_for_action,
    );
    route.post(
        &format!("{base}/actions/{{scope}}/{{action}}/form-state"),
        handlers::action_form_state,
    );
    route.get(&format!("{base}/{{record}}/revisions"), handlers::revisions);
    route.post(
        &format!("{base}/{{record}}/revisions/{{revision}}/restore"),
        handlers::restore_revision,
    );
    route.get(&format!("{base}/{{record}}"), handlers::view);
    route.get(&format!("{base}/{{record}}/edit"), handlers::edit);
    route.get(&format!("{base}/{{record}}/form"), handlers::edit_form);
    route.put(&format!("{base}/{{record}}"), handlers::update);
    route.delete(&format!("{base}/{{record}}"), handlers::destroy);
    route.get(
        &format!("{base}/{{record}}/related/{{relation}}"),
        structure::manage_related,
    );
}

/// `order_items` → `Order Items`.
pub(crate) fn headline(name: &str) -> String {
    name.split(['_', '-', '.', ' '])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// `Product details` → `product-details`.
pub(crate) fn slug(text: &str) -> String {
    text.split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

/// A naive English singular for table names: `categories` → `category`, `products` → `product`.
pub(crate) fn singular(name: &str) -> String {
    if let Some(stem) = name.strip_suffix("ies") {
        format!("{stem}y")
    } else if let Some(stem) = name.strip_suffix("sses") {
        format!("{stem}ss")
    } else if name.ends_with("ss") {
        name.to_owned()
    } else if let Some(stem) = name.strip_suffix('s') {
        stem.to_owned()
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headlines_and_singulars() {
        assert_eq!(headline("order_items"), "Order Items");
        assert_eq!(singular("categories"), "category");
        assert_eq!(singular("products"), "product");
        assert_eq!(singular("addresses"), "address");
    }
}
