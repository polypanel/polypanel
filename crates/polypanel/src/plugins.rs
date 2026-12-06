//! Plugins: a package of resources, pages, widgets, navigation, translations, and render
//! hooks that a panel takes in one call.

use std::any::Any;

use crate::panel::PanelBuilder;

/// Something a panel can take whole with [`PanelBuilder::plugin`], such as a blog or a settings
/// page from another crate. [`register`](Self::register) adds what the plugin brings with the
/// panel builder's own methods, so a plugin can do anything an application can.
///
/// ```ignore
/// use polypanel::prelude::*;
///
/// pub struct BlogPlugin {
///     navigation_group: String,
/// }
///
/// impl BlogPlugin {
///     pub fn make() -> Self {
///         Self { navigation_group: "Blog".into() }
///     }
///
///     /// Options are plain builder methods on the plugin.
///     pub fn navigation_group(mut self, group: impl Into<String>) -> Self {
///         self.navigation_group = group.into();
///         self
///     }
/// }
///
/// impl Plugin for BlogPlugin {
///     fn id(&self) -> &str {
///         "blog"
///     }
///
///     fn register(&self, panel: PanelBuilder) -> PanelBuilder {
///         panel
///             .resource(PostResource { group: self.navigation_group.clone() })
///             .translations("ar", [("Posts", "المقالات")])
///     }
/// }
///
/// Panel::make().plugin(BlogPlugin::make().navigation_group("Content"));
/// ```
pub trait Plugin: Any + Send + Sync {
    /// A unique name, such as `blog`. A panel takes each plugin once, and finds it again with
    /// [`Panel::plugin`](crate::Panel::plugin).
    fn id(&self) -> &str;

    /// Add the plugin's resources, pages, widgets, navigation, translations, render hooks,
    /// routes, and theme.
    fn register(&self, panel: PanelBuilder) -> PanelBuilder;

    /// The plugin's migrations, which `migrate` runs with the application's. Write them in the
    /// plugin crate's own `database/migrations` folder, and answer them here:
    ///
    /// ```ignore
    /// laravel::db::migrations!(fn migrations = "database/migrations");
    ///
    /// fn migrations(&self) -> Option<laravel::db::Migrations> {
    ///     Some(migrations())
    /// }
    /// ```
    ///
    /// A plugin in several panels has its migrations run once.
    fn migrations(&self) -> Option<laravel::db::Migrations> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forms::{Form, TextInput};
    use crate::panel::Panel;
    use crate::resource::Resource;
    use crate::tables::{Table, TextColumn};

    struct Posts;

    impl Resource for Posts {
        fn model_table(&self) -> &str {
            "posts"
        }

        fn form(&self, form: Form) -> Form {
            form.schema([TextInput::make("title")])
        }

        fn table(&self, table: Table) -> Table {
            table.columns([TextColumn::make("title")])
        }
    }

    struct Blog {
        group: &'static str,
    }

    impl Plugin for Blog {
        fn id(&self) -> &str {
            "blog"
        }

        fn register(&self, panel: PanelBuilder) -> PanelBuilder {
            panel.resource(Posts).navigation_groups([self.group])
        }
    }

    #[test]
    fn plugins_register_what_they_bring_and_can_be_found_again() {
        let panel = Panel::make().plugin(Blog { group: "Content" }).build();
        assert!(panel.resource("posts").is_some());
        assert!(panel.has_plugin("blog"));
        assert!(!panel.has_plugin("shop"));
        assert_eq!(panel.plugin::<Blog>().map(|blog| blog.group), Some("Content"));
    }

    #[test]
    #[should_panic(expected = "already has the `blog` plugin")]
    fn a_plugin_is_taken_once() {
        let _ = Panel::make().plugin(Blog { group: "A" }).plugin(Blog { group: "B" });
    }
}
