//! Render hooks: places in the panel's layout where a plugin or an application shows its own
//! React components, such as a banner above every page or a link under the navigation.

use serde::Serialize;
use serde_json::{Map, Value, json};

/// A place in the panel's layout. The browser renders the components registered for it there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum RenderHook {
    /// Above the sidebar's first navigation item.
    #[serde(rename = "sidebar.nav.start")]
    SidebarNavStart,
    /// Below the sidebar's last navigation item.
    #[serde(rename = "sidebar.nav.end")]
    SidebarNavEnd,
    /// In the top bar, before the search box.
    #[serde(rename = "topbar.start")]
    TopbarStart,
    /// In the top bar, before the language, theme, and user menus.
    #[serde(rename = "topbar.end")]
    TopbarEnd,
    /// Above the page's heading.
    #[serde(rename = "content.start")]
    ContentStart,
    /// Below the page's content.
    #[serde(rename = "content.end")]
    ContentEnd,
    /// At the bottom of every page.
    #[serde(rename = "footer")]
    Footer,
    /// On the login page, above the form.
    #[serde(rename = "login.form.before")]
    LoginFormBefore,
    /// On the login page, below the form.
    #[serde(rename = "login.form.after")]
    LoginFormAfter,
}

impl RenderHook {
    fn key(self) -> String {
        match serde_json::to_value(self) {
            Ok(Value::String(key)) => key,
            _ => unreachable!("render hooks serialize as strings"),
        }
    }
}

/// A component shown at a [`RenderHook`]: its registered name, settings, and the pages it shows
/// on. A plain name, as `"announcement-banner"`, shows everywhere without settings.
#[derive(Clone, Debug)]
pub struct HookComponent {
    component: String,
    props: Map<String, Value>,
    scopes: Vec<String>,
}

impl HookComponent {
    /// The component registered in the browser under `component`, with `registerComponent` or a
    /// plugin's `components`.
    pub fn make(component: impl Into<String>) -> Self {
        Self {
            component: component.into(),
            props: Map::new(),
            scopes: Vec::new(),
        }
    }

    /// Pass a setting to the component, as `.prop("message", "Sale ends Friday")`.
    #[must_use]
    pub fn prop(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.props.insert(key.into(), value.into());
        self
    }

    /// Show the component only on these pages: resource or custom page slugs, such as
    /// `products`, or `dashboard`.
    #[must_use]
    pub fn only_on<S: Into<String>>(mut self, scopes: impl IntoIterator<Item = S>) -> Self {
        self.scopes = scopes.into_iter().map(Into::into).collect();
        self
    }

    fn shows_on(&self, scope: &str) -> bool {
        self.scopes.is_empty() || self.scopes.iter().any(|candidate| candidate == scope)
    }
}

impl From<&str> for HookComponent {
    fn from(component: &str) -> Self {
        Self::make(component)
    }
}

impl From<String> for HookComponent {
    fn from(component: String) -> Self {
        Self::make(component)
    }
}

/// The components registered for each hook, in the order they were added.
#[derive(Clone, Debug, Default)]
pub(crate) struct RenderHooks(Vec<(RenderHook, HookComponent)>);

impl RenderHooks {
    pub(crate) fn add(&mut self, hook: RenderHook, component: HookComponent) {
        self.0.push((hook, component));
    }

    /// The components to show on the page `scope` (a resource or page slug, `dashboard`, or
    /// `login`), keyed by hook, as `{ "topbar.end": [{ "component": .., "props": .. }] }`.
    pub(crate) fn to_json(&self, scope: &str) -> Value {
        let mut hooks = Map::new();
        for (hook, component) in &self.0 {
            if !component.shows_on(scope) {
                continue;
            }
            let entry = hooks.entry(hook.key()).or_insert_with(|| Value::Array(Vec::new()));
            if let Value::Array(list) = entry {
                list.push(json!({ "component": component.component, "props": component.props }));
            }
        }
        Value::Object(hooks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hooks_group_their_components_and_respect_scopes() {
        let mut hooks = RenderHooks::default();
        hooks.add(RenderHook::TopbarEnd, "status".into());
        hooks.add(
            RenderHook::ContentStart,
            HookComponent::make("banner")
                .prop("message", "Sale")
                .only_on(["products"]),
        );
        hooks.add(RenderHook::TopbarEnd, "clock".into());

        assert_eq!(
            hooks.to_json("products"),
            json!({
                "topbar.end": [{ "component": "status", "props": {} }, { "component": "clock", "props": {} }],
                "content.start": [{ "component": "banner", "props": { "message": "Sale" } }],
            })
        );
        assert_eq!(hooks.to_json("dashboard")["content.start"], Value::Null);
    }
}
