import { useMemo, useState } from 'react';
import { highlightRust } from '../utils/highlightRust';
import { TechLogo, type TechId } from './TechLogo';

type Props = {
    onNavigate: (path: string) => void;
};

type ShowcaseTab = {
    id: string;
    label: string;
    title: string;
    description: string;
    docPath: string;
    filename: string;
    urlPath: string;
    shots: { label: string; src: string; alt: string }[];
    code: string;
};

const SHOWCASE_TABS: ShowcaseTab[] = [
    {
        id: 'panel',
        label: 'Panel Builder',
        title: 'Complete Admin Panels & Dashboards',
        description: 'Auth, MFA, multi-tenancy, global search, charts, stats, and notifications configured in one fluent builder.',
        docPath: '/rust/docs/panels',
        filename: 'src/admin/mod.rs',
        urlPath: 'app.acme.test/admin',
        shots: [{ label: 'Dashboard', src: '/screenshots/dashboard.png', alt: 'PolyPanel dashboard with stats and charts' }],
        code: `use polypanel::prelude::*;

pub fn panel() -> Panel {
    Panel::make()
        .path("/admin")
        .brand_name("Acme")
        .primary_color("amber")
        .login::<User>()
        .mfa()
        .resource(ProductResource)
        .widgets([
            Stat::count("Products", "products")
                .icon("shopping-bag")
                .description("In the catalog"),
            Stat::sum("Units in stock", "products", "stock")
                .color("info")
                .icon("archive-box"),
        ])
        .widget(Chart::line("New customers", "customers").per_day("created_at", 14))
        .widget(Chart::doughnut("By status", "products").group_by("status"))
        .build()
}`,
    },
    {
        id: 'tables',
        label: 'Table Builder',
        title: 'Interactive Data Tables, Filters & CSV Imports',
        description: 'Searchable, sortable, inline-editable columns with queued CSV exports and row-by-row validated imports.',
        docPath: '/rust/docs/tables',
        filename: 'src/admin/products.rs',
        urlPath: 'app.acme.test/admin/products',
        shots: [
            { label: 'Table', src: '/screenshots/list.png', alt: 'PolyPanel list table interface' },
            { label: 'Filters', src: '/screenshots/filters.png', alt: 'PolyPanel table filters popover' },
            { label: 'CSV Import', src: '/screenshots/import.png', alt: 'PolyPanel CSV import modal' },
        ],
        code: `fn table(&self, table: Table) -> Table {
    table
        .columns([
            TextColumn::make("name").searchable().sortable().description("sku"),
            TextColumn::make("category.name").label("Category").sortable(),
            TextColumn::make("price").money("USD").sortable(),
            TextColumn::make("status")
                .colors([("draft", "gray"), ("published", "success")]),
            ToggleColumn::make("is_featured").label("Featured"),
            TextColumn::make("published_at").since().sortable().toggleable(),
        ])
        .filters([
            SelectFilter::make("status")
                .options([("draft", "Draft"), ("published", "Published")]),
            SelectFilter::make("category_id")
                .label("Category")
                .relationship("categories", "name"),
            TernaryFilter::make("is_featured").label("Featured"),
        ])
        .default_sort("name", false)
}`,
    },
    {
        id: 'forms',
        label: 'Form Builder',
        title: '20+ Rich Form Fields & Server Validation',
        description: 'Sections, tabs, wizards, reactive fields, repeaters, block builders, input masks, and typed validation rules.',
        docPath: '/rust/docs/forms',
        filename: 'src/admin/products.rs',
        urlPath: 'app.acme.test/admin/products/1/edit',
        shots: [
            { label: 'Edit Form', src: '/screenshots/edit.png', alt: 'PolyPanel form builder edit page' },
            { label: 'Validation', src: '/screenshots/validation.png', alt: 'PolyPanel form validation errors' },
        ],
        code: `fn form(&self, form: Form) -> Form {
    form.columns(2).schema([
        Section::make("Product details").columns(2).schema([
            TextInput::make("name").required().max_length(255),
            TextInput::make("sku").label("SKU").required().unique(),
            Select::make("category_id")
                .label("Category")
                .relationship("categories", "name"),
            TextInput::make("price")
                .numeric()
                .required()
                .min_value(0.0)
                .prefix("$"),
            MarkdownEditor::make("description").column_span_full(),
            Toggle::make("is_featured").label("Featured"),
        ]),
    ])
}`,
    },
    {
        id: 'infolists',
        label: 'Infolist Builder',
        title: 'Clean Read-Only Record Views',
        description: 'Compose structured detail pages with copyable entries, colored badges, repeatables, and mirrored layouts.',
        docPath: '/rust/docs/infolists',
        filename: 'src/admin/products.rs',
        urlPath: 'app.acme.test/admin/products/1',
        shots: [{ label: 'View Page', src: '/screenshots/view.png', alt: 'PolyPanel infolist view page' }],
        code: `fn infolist(&self, infolist: Infolist) -> Infolist {
    infolist.columns(3).schema([
        Section::make("Product").columns(2).column_span(2).schema([
            TextEntry::make("name"),
            TextEntry::make("sku").label("SKU").copyable(),
            TextEntry::make("category.name")
                .label("Category")
                .placeholder("Uncategorized"),
            TextEntry::make("status")
                .colors([("draft", "gray"), ("published", "success")]),
            TextEntry::make("tags").list(),
        ]),
        Section::make("Pricing").column_span(1).schema([
            TextEntry::make("price").money("USD"),
            TextEntry::make("stock").numeric(0).suffix("in stock"),
            IconEntry::make("is_featured").label("Featured"),
        ]),
    ])
}`,
    },
    {
        id: 'themes',
        label: 'Dark Mode & RTL',
        title: 'First-Class Dark Mode & Arabic RTL',
        description: 'Built-in light/dark palettes, custom brand colors, locale switching, and full right-to-left interface mirroring.',
        docPath: '/rust/docs/panels',
        filename: 'src/admin/mod.rs',
        urlPath: 'app.acme.test/admin/products',
        shots: [
            { label: 'Dark Mode', src: '/screenshots/dark.png', alt: 'PolyPanel dark mode interface' },
            { label: 'Arabic RTL', src: '/screenshots/rtl.png', alt: 'PolyPanel Arabic RTL interface' },
        ],
        code: `Panel::make()
    .path("/admin")
    .brand_name("Acme")
    .primary_color("amber")
    .dark_mode(true)
    .locales(["en", "ar"])
    .default_locale("ar")
    .resource(ProductResource)
    .resource(OrderResource)
    .build()`,
    },
];

const BACKENDS: {
    id: TechId;
    name: string;
    homePath: string;
    docsPath: string;
    status: string;
    live: boolean;
    desc: string;
}[] = [
    {
        id: 'rust',
        name: 'Laravel Rust',
        homePath: '/rust',
        docsPath: '/rust/docs',
        status: 'Available Now',
        live: true,
        desc: 'Complete Filament-style panels, resources, forms, tables, infolists, actions, tenancy, and SchemaEngine in Rust.',
    },
    {
        id: 'php',
        name: 'Laravel PHP',
        homePath: '/php',
        docsPath: '/php/docs',
        status: 'Available Now',
        live: true,
        desc: 'Eloquent-backed panels for Laravel 11, 12, and 13: resources, forms, tables, actions, tenancy, and a visual module builder.',
    },
    {
        id: 'go',
        name: 'Laravel Go',
        homePath: '/go',
        docsPath: '/go/docs',
        status: 'Coming Soon',
        live: false,
        desc: 'High-throughput Go backend adapter sharing the unified PolyPanel UI and SchemaEngine protocol.',
    },
];

const FRONTENDS: {
    id: TechId;
    name: string;
    homePath: string;
    docsPath: string;
    status: string;
    live: boolean;
    desc: string;
}[] = [
    {
        id: 'react',
        name: 'React (@polypanel/react)',
        homePath: '/react',
        docsPath: '/react/docs',
        status: 'Available Now',
        live: true,
        desc: 'Production-ready React + Inertia + Tailwind CSS pages, components, dark mode, RTL mirroring, and custom widgets.',
    },
    {
        id: 'vue',
        name: 'Vue (@polypanel/vue)',
        homePath: '/vue',
        docsPath: '/vue/docs',
        status: 'Coming Soon',
        live: false,
        desc: 'Native Vue 3 + Inertia renderer consuming the exact same canonical JSON props and theme tokens.',
    },
];

const FEATURES = [
    {
        title: 'Panels, Auth & MFA',
        desc: 'Login, registration, password reset, email verification, multi-factor auth, and multiple panels in one app.',
        path: '/rust/docs/panels',
        icon: (
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9">
                <rect x="3" y="3" width="18" height="18" rx="3" />
                <path d="M9 3v18M3 9h6" />
            </svg>
        ),
    },
    {
        title: 'Multi-Tenancy',
        desc: 'Scope records automatically by team with tenant-prefixed URLs, team switcher, and tenant profile pages.',
        path: '/rust/docs/tenancy',
        icon: (
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9">
                <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" />
                <circle cx="9" cy="7" r="4" />
                <path d="M22 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75" />
            </svg>
        ),
    },
    {
        title: 'Form Builder',
        desc: '20+ fields including RichEditor, Markdown, CodeEditor, Repeater, Block Builder, MorphToSelect, and FileUpload.',
        path: '/rust/docs/forms',
        icon: (
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9">
                <path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7" />
                <path d="M18.5 2.5a2.12 2.12 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z" />
            </svg>
        ),
    },
    {
        title: 'Tables & CSV Imports',
        desc: 'Column groups, inline editing, summaries, drag-and-drop reordering, queued exports, and validated CSV imports.',
        path: '/rust/docs/tables',
        icon: (
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9">
                <rect x="3" y="4" width="18" height="16" rx="2" />
                <path d="M3 10h18M9 4v16" />
            </svg>
        ),
    },
    {
        title: 'Actions & Modals',
        desc: 'Header, record, and bulk actions with confirmation prompts, slide-over modals, and custom modal forms.',
        path: '/rust/docs/actions',
        icon: (
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9">
                <polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2" />
            </svg>
        ),
    },
    {
        title: 'Notifications & Widgets',
        desc: 'Toast alerts, persistent database notifications under a bell, stat cards, Chart.js charts, and table widgets.',
        path: '/rust/docs/dashboard',
        icon: (
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9">
                <path d="M3 3v18h18" />
                <path d="M7 14l4-4 4 3 5-6" strokeLinecap="round" strokeLinejoin="round" />
            </svg>
        ),
    },
    {
        title: 'Hybrid Schema Engine',
        desc: 'Compile resources and declarative JSON schemas with SHA-256 deduplication and AI/builder source protection.',
        path: '/rust/docs/engine',
        icon: (
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9">
                <rect x="4" y="4" width="16" height="16" rx="2" />
                <rect x="9" y="9" width="6" height="6" />
                <path d="M9 1v3M15 1v3M9 20v3M15 20v3M20 9h3M20 14h3M1 9h3M1 14h3" />
            </svg>
        ),
    },
    {
        title: 'Plugins & React UI',
        desc: 'Extend panels with render hooks, custom React pages, reusable plugin packages, and end-to-end Rust tests.',
        path: '/rust/docs/plugins',
        icon: (
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9">
                <path d="M12 2l3.09 6.26L22 9.27l-5 4.87L18.18 22 12 18.56 5.82 22 7 14.14l-5-4.87 6.91-1.01L12 2z" />
            </svg>
        ),
    },
];

export function Landing({ onNavigate }: Props) {
    const [activeTabId, setActiveTabId] = useState<string>('panel');
    const [activeShotIdx, setActiveShotIdx] = useState<number>(0);
    const [copiedCode, setCopiedCode] = useState(false);
    const [copiedCmd, setCopiedCmd] = useState(false);

    const activeTab = useMemo(
        () => SHOWCASE_TABS.find((t) => t.id === activeTabId) ?? SHOWCASE_TABS[0],
        [activeTabId]
    );
    const activeShot = activeTab.shots[activeShotIdx] ?? activeTab.shots[0];
    const highlightedCode = useMemo(() => highlightRust(activeTab.code), [activeTab.code]);

    const go = (path: string) => (e: React.MouseEvent) => {
        e.preventDefault();
        onNavigate(path);
    };

    function selectTab(id: string) {
        setActiveTabId(id);
        setActiveShotIdx(0);
    }

    function copyInstall() {
        navigator.clipboard?.writeText('cargo run -- polypanel:install');
        setCopiedCmd(true);
        setTimeout(() => setCopiedCmd(false), 1600);
    }

    function copyShowcaseCode() {
        navigator.clipboard?.writeText(activeTab.code);
        setCopiedCode(true);
        setTimeout(() => setCopiedCode(false), 1600);
    }

    return (
        <div className="landing-wrap">
            <div className="hero-bg-aura" aria-hidden="true" />
            <div className="hero-bg-grid" aria-hidden="true" />

            <main className="landing">
                {/* Hero */}
                <section className="hero-centered">
                    <a href="/rust/docs/engine" className="hero-pill" onClick={go('/rust/docs/engine')}>
                        <span className="hero-pill-dot">✦</span>
                        <span>PolyPanel v0.1 · Schema Engine &amp; Filament DX for Laravel Rust</span>
                        <span aria-hidden="true">→</span>
                    </a>

                    <h1 className="hero-title">
                        Accelerated admin panels for{' '}
                        <span className="hero-title-accent">Laravel Rust.</span>
                    </h1>

                    <p className="hero-subtitle">
                        Build polished admin panels, forms, tables, infolists, and dashboards with a fluent
                        Filament-inspired API — rendered seamlessly through Inertia and React with zero Livewire
                        lock-in.
                    </p>

                    <div className="hero-actions">
                        <a href="/rust/docs/getting-started" className="btn-primary" onClick={go('/rust/docs/getting-started')}>
                            Get started
                            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4">
                                <path d="M5 12h14M13 5l7 7-7 7" strokeLinecap="round" strokeLinejoin="round" />
                            </svg>
                        </a>
                        <a href="/rust/docs" className="btn-secondary" onClick={go('/rust/docs')}>
                            Browse documentation
                        </a>
                    </div>

                    <div className="hero-install-bar">
                        <span className="hero-install-prompt">$</span>
                        <span>cargo run -- polypanel:install</span>
                        <button type="button" className="hero-install-copy" onClick={copyInstall}>
                            {copiedCmd ? 'Copied!' : 'Copy'}
                        </button>
                    </div>
                </section>

                {/* Interactive Filament-style Package Showcase */}
                <section className="showcase-section" aria-label="Interactive component showcase">
                    <div className="showcase-tabs" role="tablist" aria-label="PolyPanel builders">
                        {SHOWCASE_TABS.map((tab) => (
                            <button
                                key={tab.id}
                                type="button"
                                role="tab"
                                aria-selected={tab.id === activeTab.id}
                                className={`showcase-tab ${tab.id === activeTab.id ? 'active' : ''}`}
                                onClick={() => selectTab(tab.id)}
                            >
                                {tab.label}
                            </button>
                        ))}
                    </div>

                    <div className="showcase-stage">
                        <div className="showcase-stage-top">
                            <div className="showcase-stage-meta">
                                <h2 className="showcase-stage-title">{activeTab.title}</h2>
                                <p className="showcase-stage-desc">{activeTab.description}</p>
                            </div>

                            <div className="showcase-stage-controls">
                                {activeTab.shots.length > 1 && (
                                    <div className="shot-switcher" role="group" aria-label="Switch preview screenshot">
                                        {activeTab.shots.map((shot, idx) => (
                                            <button
                                                key={shot.src}
                                                type="button"
                                                className={`shot-switch-btn ${idx === activeShotIdx ? 'active' : ''}`}
                                                onClick={() => setActiveShotIdx(idx)}
                                            >
                                                {shot.label}
                                            </button>
                                        ))}
                                    </div>
                                )}

                                <a href={activeTab.docPath} className="showcase-doc-link" onClick={go(activeTab.docPath)}>
                                    Read docs →
                                </a>
                            </div>
                        </div>

                        <div className="showcase-split">
                            <div className="showcase-preview-pane">
                                <div className="browser-frame">
                                    <div className="browser-chrome">
                                        <div className="browser-dots" aria-hidden="true">
                                            <span />
                                            <span />
                                            <span />
                                        </div>
                                        <div className="browser-url">{activeTab.urlPath}</div>
                                    </div>
                                    <img src={activeShot.src} alt={activeShot.alt} />
                                </div>
                            </div>

                            <div className="showcase-code-pane">
                                <div className="showcase-code-header">
                                    <span className="showcase-filename">
                                        <span className="file-dot" />
                                        {activeTab.filename}
                                    </span>
                                    <button type="button" className="code-copy-btn" onClick={copyShowcaseCode}>
                                        {copiedCode ? 'Copied' : 'Copy'}
                                    </button>
                                </div>
                                <pre>
                                    <code dangerouslySetInnerHTML={{ __html: highlightedCode }} />
                                </pre>
                            </div>
                        </div>
                    </div>
                </section>

                {/* Backends & Frontends Ecosystem Hub */}
                <section className="backends-section">
                    <div className="section-header">
                        <div className="section-eyebrow">Multi-Backend · Multi-Frontend</div>
                        <h2 className="section-title">Choose your stack documentation.</h2>
                        <p className="section-desc">
                            Every PolyPanel backend and frontend speaks the same canonical JSON protocol. Rust, PHP,
                            and React are ready today; Go and Vue are coming soon.
                        </p>
                    </div>

                    <div className="ecosystem-sublabel">Backends</div>
                    <div className="backends-grid">
                        {BACKENDS.map((b) => (
                            <a
                                key={b.id}
                                href={b.homePath}
                                className={`backend-card ${b.live ? 'live' : 'soon'}`}
                                onClick={go(b.homePath)}
                            >
                                <div className="backend-card-top">
                                    <div className="backend-card-identity">
                                        <TechLogo tech={b.id} size={30} />
                                        <span className="backend-card-path">{b.homePath}</span>
                                    </div>
                                    <span className={`backend-status-pill ${b.live ? 'live' : 'soon'}`}>{b.status}</span>
                                </div>
                                <h3>{b.name}</h3>
                                <p>{b.desc}</p>
                                <span className="feature-card-link">
                                    {b.live ? `Explore ${b.name} →` : `View ${b.name} page →`}
                                </span>
                            </a>
                        ))}
                    </div>

                    <div className="ecosystem-sublabel" style={{ marginTop: 28 }}>Frontends</div>
                    <div className="frontends-grid">
                        {FRONTENDS.map((f) => (
                            <a
                                key={f.id}
                                href={f.homePath}
                                className={`backend-card ${f.live ? 'live' : 'soon'}`}
                                onClick={go(f.homePath)}
                            >
                                <div className="backend-card-top">
                                    <div className="backend-card-identity">
                                        <TechLogo tech={f.id} size={30} />
                                        <span className="backend-card-path">{f.homePath}</span>
                                    </div>
                                    <span className={`backend-status-pill ${f.live ? 'live' : 'soon'}`}>{f.status}</span>
                                </div>
                                <h3>{f.name}</h3>
                                <p>{f.desc}</p>
                                <span className="feature-card-link">
                                    {f.live ? 'Explore React page →' : 'View Vue page →'}
                                </span>
                            </a>
                        ))}
                    </div>
                </section>

                {/* Features Grid */}
                <section className="features-section">
                    <div className="section-header">
                        <div className="section-eyebrow">Batteries Included</div>
                        <h2 className="section-title">Everything you need to ship fast.</h2>
                        <p className="section-desc">
                            Designed around Filament&apos;s ergonomic developer experience, backed by Rust&apos;s type
                            safety and React&apos;s interactive ecosystem.
                        </p>
                    </div>

                    <div className="features-grid">
                        {FEATURES.map((f) => (
                            <a key={f.title} href={f.path} className="feature-card" onClick={go(f.path)}>
                                <div className="feature-icon">{f.icon}</div>
                                <h3>{f.title}</h3>
                                <p>{f.desc}</p>
                                <span className="feature-card-link">Explore guide →</span>
                            </a>
                        ))}
                    </div>
                </section>

                {/* Architecture Section */}
                <section className="arch-section">
                    <div className="arch-card">
                        <div>
                            <div className="section-eyebrow">Schema-Driven Architecture</div>
                            <h2 className="section-title">One canonical JSON contract.</h2>
                            <p className="section-desc">
                                Write idiomatic Rust Resources or compile declarative JSON schemas with{' '}
                                <code>polypanel:compile</code>. Every page renders through clean Inertia props in{' '}
                                <code>@polypanel/react</code>.
                            </p>

                            <ul className="arch-list">
                                <li>
                                    <span className="arch-check">✓</span>
                                    <span>Compile-time Rust builders paired with runtime JSON module registration.</span>
                                </li>
                                <li>
                                    <span className="arch-check">✓</span>
                                    <span>SHA-256 hash deduplication, versioned schemas, and AI/builder source protection.</span>
                                </li>
                                <li>
                                    <span className="arch-check">✓</span>
                                    <span>Drop-in React pages you can customize, theme, or extend with render hooks.</span>
                                </li>
                            </ul>

                            <a href="/rust/docs/protocol" className="btn-secondary" onClick={go('/rust/docs/protocol')}>
                                Read the JSON Protocol →
                            </a>
                        </div>

                        <div className="arch-pipeline" aria-label="PolyPanel compilation pipeline">
                            <div className="pipeline-node">
                                <div>
                                    <div className="pipeline-node-title">Rust Resources &amp; JSON Schemas</div>
                                    <div className="pipeline-node-sub">Panel, Form, Table, Infolist, Actions</div>
                                </div>
                                <span className="pipeline-badge">polypanel</span>
                            </div>
                            <div className="pipeline-arrow" aria-hidden="true">↓</div>
                            <div className="pipeline-node highlight">
                                <div>
                                    <div className="pipeline-node-title">Hybrid SchemaEngine</div>
                                    <div className="pipeline-node-sub">Scanners · Filters · Versioned DatabaseDriver</div>
                                </div>
                                <span className="pipeline-badge">canonical JSON</span>
                            </div>
                            <div className="pipeline-arrow" aria-hidden="true">↓</div>
                            <div className="pipeline-node">
                                <div>
                                    <div className="pipeline-node-title">Inertia Frontend Renderers</div>
                                    <div className="pipeline-node-sub">React (Ready) · Vue (Coming Soon) · Dark Mode · RTL</div>
                                </div>
                                <span className="pipeline-badge">@polypanel/react</span>
                            </div>
                        </div>
                    </div>
                </section>

                {/* CTA Banner */}
                <section className="cta-banner">
                    <div className="cta-banner-inner">
                        <h2>Ready to build your admin panel?</h2>
                        <p>
                            Install PolyPanel in minutes, generate your first resource from an existing database table,
                            and customize every field and column in Rust.
                        </p>
                        <div className="hero-actions" style={{ marginBottom: 0 }}>
                            <a href="/rust/docs/getting-started" className="btn-primary" onClick={go('/rust/docs/getting-started')}>
                                Start building →
                            </a>
                            <a href="/rust/docs/PLAN" className="btn-secondary" onClick={go('/rust/docs/PLAN')}>
                                View Master Plan
                            </a>
                        </div>
                    </div>
                </section>
            </main>

            {/* Footer */}
            <footer className="site-footer">
                <div className="footer-inner">
                    <div className="footer-grid">
                        <div className="footer-brand">
                            <a href="/" className="brand-link" onClick={go('/')}>
                                <svg className="brand-logo" viewBox="0 0 36 36" fill="none" aria-hidden="true">
                                    <defs>
                                        <linearGradient id="pp-amber-footer" x1="4" y1="2" x2="32" y2="34" gradientUnits="userSpaceOnUse">
                                            <stop stopColor="#FBBF24" />
                                            <stop offset="0.55" stopColor="#F59E0B" />
                                            <stop offset="1" stopColor="#D97706" />
                                        </linearGradient>
                                    </defs>
                                    <rect x="2" y="2" width="32" height="32" rx="9" fill="url(#pp-amber-footer)" />
                                    <path d="M18 9L27 14L18 19L9 14L18 9Z" fill="#FFFFFF" />
                                    <path d="M9 18.5L18 23.5L27 18.5" stroke="#FFFFFF" strokeWidth="2.3" strokeLinecap="round" strokeLinejoin="round" opacity="0.88" />
                                    <path d="M9 23L18 28L27 23" stroke="#FFFFFF" strokeWidth="2.3" strokeLinecap="round" strokeLinejoin="round" opacity="0.62" />
                                </svg>
                                <span>PolyPanel</span>
                            </a>
                            <p>
                                Filament-style admin panels for Laravel Rust, powered by Inertia, React, and a canonical
                                schema engine.
                            </p>
                        </div>

                        <div className="footer-col">
                            <h4>Backends</h4>
                            <ul>
                                <li><a href="/rust" onClick={go('/rust')}>Laravel Rust</a></li>
                                <li><a href="/rust/docs" onClick={go('/rust/docs')}>Rust Documentation</a></li>
                                <li><a href="/php" onClick={go('/php')}>Laravel PHP</a></li>
                                <li><a href="/php/docs" onClick={go('/php/docs')}>PHP Docs</a></li>
                                <li><a href="/go" onClick={go('/go')}>Laravel Go (Soon)</a></li>
                            </ul>
                        </div>

                        <div className="footer-col">
                            <h4>Frontends</h4>
                            <ul>
                                <li><a href="/react" onClick={go('/react')}>React Home</a></li>
                                <li><a href="/react/docs" onClick={go('/react/docs')}>React Documentation</a></li>
                                <li><a href="/vue" onClick={go('/vue')}>Vue Home (Soon)</a></li>
                                <li><a href="/vue/docs" onClick={go('/vue/docs')}>Vue Docs (Soon)</a></li>
                            </ul>
                        </div>

                        <div className="footer-col">
                            <h4>Architecture</h4>
                            <ul>
                                <li><a href="/rust/docs/engine" onClick={go('/rust/docs/engine')}>Schema Engine</a></li>
                                <li><a href="/rust/docs/protocol" onClick={go('/rust/docs/protocol')}>JSON Protocol</a></li>
                                <li><a href="/rust/docs/plugins" onClick={go('/rust/docs/plugins')}>Plugins</a></li>
                                <li><a href="/rust/docs/roadmap" onClick={go('/rust/docs/roadmap')}>Roadmap</a></li>
                            </ul>
                        </div>
                    </div>

                    <div className="footer-bottom">
                        <span>MIT License · PolyPanel</span>
                        <a href="https://github.com/polypanel/polypanel" target="_blank" rel="noreferrer">
                            GitHub Repository ↗
                        </a>
                    </div>
                </div>
            </footer>
        </div>
    );
}
