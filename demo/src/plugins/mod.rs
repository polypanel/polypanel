//! Plugins the demo panel takes. Each one could live in its own crate: it only uses PolyPanel's
//! public API, and its React half is registered in `resources/js/app.tsx`.

pub mod store_tools;
pub mod workspace_theme;
