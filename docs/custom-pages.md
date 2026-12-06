# Custom pages

A custom page is any React page, inside the panel's layout and navigation. Generate one with
`make:polypanel-page Reports`, or write the two halves yourself.

The Rust half names the page and loads its props:

```rust
use polypanel::prelude::*;
use laravel::db;
use serde_json::{Map, json};

pub struct ReportsPage;

impl CustomPage for ReportsPage {
    fn slug(&self) -> &str {
        "reports"
    }

    fn title(&self) -> String {
        "Reports".into()
    }

    fn component(&self) -> &str {
        "Admin/Reports"
    }

    fn navigation_icon(&self) -> &str {
        "chart-bar"
    }

    fn props<'a>(&'a self, _viewer: &'a Viewer) -> PropsFuture<'a> {
        Box::pin(async move {
            let products = db::table("products").count().await?;
            let mut props = Map::new();
            props.insert("products".into(), json!(products));
            Ok(props)
        })
    }
}
```

Register it with `Panel::make().page(ReportsPage)`. It is served at `/admin/reports`.

| Method | Default | |
| --- | --- | --- |
| `slug`, `title`, `component` | | The URL segment, the title, and the Inertia component |
| `navigation_icon` | `document-text` | |
| `navigation_group`, `navigation_sort` | none, `0` | |
| `show_in_navigation` | `true` | |
| `can_access(viewer)` | `true` | Otherwise the page answers 403 and leaves the navigation |
| `props(viewer)` | none | The page's own props |

The React half, `resources/js/pages/Admin/Reports.tsx`, gets the panel and the title along with
the page's own props:

```tsx
import { Layout, type PanelProps, useT } from '@polypanel/react';

type Props = { panel: PanelProps; title: string; products: number };

export default function Reports({ panel, title, products }: Props) {
    const t = useT();
    return (
        <Layout panel={panel} title={t(title)}>
            <div className="rounded-xl bg-surface p-6 shadow-sm ring-1 ring-gray-950/5">
                {t(':count products', { count: products })}
            </div>
        </Layout>
    );
}
```
