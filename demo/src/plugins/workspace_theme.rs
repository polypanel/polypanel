//! A theme as a plugin: the workspace panel's teal color, the Cairo font (which has Arabic
//! letters), rounder cards, and a stylesheet of its own, `public/css/workspace.css`.

use polypanel::prelude::*;

pub struct WorkspaceThemePlugin;

impl Plugin for WorkspaceThemePlugin {
    fn id(&self) -> &str {
        "workspace-theme"
    }

    fn register(&self, panel: PanelBuilder) -> PanelBuilder {
        panel
            .primary_color("#0f766e")
            .font("Cairo")
            .css_variable("--radius-xl", "1rem")
            .stylesheet("/css/workspace.css")
    }
}
