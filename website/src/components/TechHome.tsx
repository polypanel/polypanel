import { useMemo, useState } from 'react';
import { highlightCode } from '../utils/highlightRust';
import { TechLogo, type TechId } from './TechLogo';

type Props = {
    tech: TechId;
    onNavigate: (path: string) => void;
};

type DemoSlide = {
    id: string;
    label: string;
    filename: string;
    lang: 'rust' | 'php' | 'go' | 'tsx' | 'vue';
    urlPath: string;
    shot?: { src: string; alt: string };
    code: string;
};

type TechConfig = {
    id: TechId;
    name: string;
    shortName: string;
    role: string;
    live: boolean;
    statusLabel: string;
    routePath: string;
    docsPath: string;
    installCmd?: string;
    accentClass: string;
    headlinePrefix: string;
    headlineAccent: string;
    subtitle: string;
    primaryCta: { label: string; path: string };
    secondaryCta: { label: string; path: string };
    slides: DemoSlide[];
    highlights: { title: string; desc: string; path?: string }[];
};

const TECH_CONFIGS: Record<TechId, TechConfig> = {
    rust: {
        id: 'rust',
        name: 'Laravel Rust',
        shortName: 'Rust',
        role: 'Backend Framework',
        live: true,
        statusLabel: 'Available Now · v0.1',
        routePath: '/rust',
        docsPath: '/rust/docs',
        installCmd: 'cargo run -- polypanel:install',
        accentClass: 'tech-accent-rust',
        headlinePrefix: 'Filament-style admin panels for ',
        headlineAccent: 'Laravel Rust.',
        subtitle:
            'Describe resources, forms, tables, infolists, actions, and widgets in type-safe Rust. PolyPanel compiles them to one canonical JSON contract and renders every page with Inertia and React.',
        primaryCta: { label: 'Get Started with Rust', path: '/rust/docs/getting-started' },
        secondaryCta: { label: 'Browse Rust Docs', path: '/rust/docs' },
        slides: [
            {
                id: 'panel',
                label: 'Panel & Widgets',
                filename: 'src/admin/mod.rs',
                lang: 'rust',
                urlPath: 'app.acme.test/admin',
                shot: { src: '/screenshots/dashboard.png', alt: 'PolyPanel Rust dashboard' },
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
                .color("info"),
        ])
        .widget(Chart::line("New customers", "customers").per_day("created_at", 14))
        .build()
}`,
            },
            {
                id: 'table',
                label: 'Table Builder',
                filename: 'src/admin/products.rs',
                lang: 'rust',
                urlPath: 'app.acme.test/admin/products',
                shot: { src: '/screenshots/list.png', alt: 'PolyPanel Rust table' },
                code: `fn table(&self, table: Table) -> Table {
    table
        .columns([
            TextColumn::make("name").searchable().sortable().description("sku"),
            TextColumn::make("category.name").label("Category").sortable(),
            TextColumn::make("price").money("USD").sortable(),
            TextColumn::make("status")
                .colors([("draft", "gray"), ("published", "success")]),
            ToggleColumn::make("is_featured").label("Featured"),
        ])
        .filters([
            SelectFilter::make("status")
                .options([("draft", "Draft"), ("published", "Published")]),
            TernaryFilter::make("is_featured").label("Featured"),
        ])
        .default_sort("name", false)
}`,
            },
            {
                id: 'form',
                label: 'Form Builder',
                filename: 'src/admin/products.rs',
                lang: 'rust',
                urlPath: 'app.acme.test/admin/products/1/edit',
                shot: { src: '/screenshots/edit.png', alt: 'PolyPanel Rust form' },
                code: `fn form(&self, form: Form) -> Form {
    form.columns(2).schema([
        Section::make("Product details").columns(2).schema([
            TextInput::make("name").required().max_length(255),
            TextInput::make("sku").label("SKU").required().unique(),
            Select::make("category_id")
                .label("Category")
                .relationship("categories", "name"),
            TextInput::make("price").numeric().required().prefix("$"),
            MarkdownEditor::make("description").column_span_full(),
            Toggle::make("is_featured").label("Featured"),
        ]),
    ])
}`,
            },
            {
                id: 'infolist',
                label: 'Infolist View',
                filename: 'src/admin/products.rs',
                lang: 'rust',
                urlPath: 'app.acme.test/admin/products/1',
                shot: { src: '/screenshots/view.png', alt: 'PolyPanel Rust infolist' },
                code: `fn infolist(&self, infolist: Infolist) -> Infolist {
    infolist.columns(3).schema([
        Section::make("Product").columns(2).column_span(2).schema([
            TextEntry::make("name"),
            TextEntry::make("sku").label("SKU").copyable(),
            TextEntry::make("status")
                .colors([("draft", "gray"), ("published", "success")]),
        ]),
        Section::make("Pricing").column_span(1).schema([
            TextEntry::make("price").money("USD"),
            TextEntry::make("stock").numeric(0).suffix("in stock"),
            IconEntry::make("is_featured").label("Featured"),
        ]),
    ])
}`,
            },
        ],
        highlights: [
            {
                title: 'Zero-Boilerplate Generators',
                desc: 'Run make:polypanel-resource Product --generate to inspect your database table and scaffold complete forms and tables.',
                path: '/rust/docs/getting-started',
            },
            {
                title: 'Auth, MFA & Multi-Tenancy',
                desc: 'Built-in login, registration, password reset, TOTP MFA, and tenant-scoped team panels out of the box.',
                path: '/rust/docs/tenancy',
            },
            {
                title: '20+ Form Fields & Editable Tables',
                desc: 'RichEditor, Repeaters, Block Builders, MorphToSelect, inline table editing, queued exports, and CSV imports.',
                path: '/rust/docs/forms',
            },
            {
                title: 'Hybrid SchemaEngine',
                desc: 'Compile static Rust resources alongside runtime JSON schemas with SHA-256 deduplication and AI/builder protection.',
                path: '/rust/docs/engine',
            },
        ],
    },
    react: {
        id: 'react',
        name: 'React Renderer',
        shortName: 'React',
        role: 'Frontend Package · @polypanel/react',
        live: true,
        statusLabel: 'Available Now · v0.1',
        routePath: '/react',
        docsPath: '/react/docs',
        installCmd: 'npm install github:polypanel/react',
        accentClass: 'tech-accent-react',
        headlinePrefix: 'One React UI package for ',
        headlineAccent: 'every PolyPanel backend.',
        subtitle:
            '@polypanel/react ships 12 Inertia-powered admin pages, Tailwind CSS theme tokens, zero-flash dark mode, full Arabic RTL mirroring, and reusable primitives for your custom pages and widgets.',
        primaryCta: { label: 'Read React Docs', path: '/react/docs' },
        secondaryCta: { label: 'Custom Pages Guide', path: '/rust/docs/custom-pages' },
        slides: [
            {
                id: 'pages',
                label: 'Inertia Pages',
                filename: 'resources/js/pages/PolyPanel/ListRecords.tsx',
                lang: 'tsx',
                urlPath: 'app.acme.test/admin/products',
                shot: { src: '/screenshots/dark.png', alt: 'PolyPanel React Dark Mode' },
                code: `// One-line re-export generated by polypanel:install
export { default } from '@polypanel/react/pages/ListRecords';

// Or override any page with your own custom React component:
import { Layout, Icon, useT } from '@polypanel/react';
import type { PanelProps } from '@polypanel/react';

export default function SalesOverview({ panel }: { panel: PanelProps }) {
    const t = useT();

    return (
        <Layout panel={panel} title={t('Sales Overview')}>
            <div className="rounded-xl bg-surface p-6">
                <Icon name="chart-bar" className="h-5 w-5" />
                <p>{t('Showing :count orders', { count: 42 })}</p>
            </div>
        </Layout>
    );
}`,
            },
            {
                id: 'rtl',
                label: 'Dark Mode & RTL',
                filename: 'resources/js/pages/Admin/ArabicReport.tsx',
                lang: 'tsx',
                urlPath: 'app.acme.test/admin/products',
                shot: { src: '/screenshots/rtl.png', alt: 'PolyPanel React Arabic RTL' },
                code: `import { Layout, useLanguage, useT } from '@polypanel/react';

export default function ArabicReport({ panel }) {
    const { code, dir } = useLanguage(); // e.g. { code: 'ar', dir: 'rtl' }
    const t = useT();

    return (
        <Layout panel={panel} title={t('Reports')}>
            <section dir={dir} className="rounded-xl bg-surface p-6 text-start">
                <span className="ms-2 font-semibold">{code.toUpperCase()}</span>
                <p className="mt-2">{t('Delete selected (:count)', { count: 3 })}</p>
            </section>
        </Layout>
    );
}`,
            },
            {
                id: 'widgets',
                label: 'Custom Widgets',
                filename: 'resources/js/app.tsx',
                lang: 'tsx',
                urlPath: 'app.acme.test/admin',
                shot: { src: '/screenshots/dashboard.png', alt: 'PolyPanel React Dashboard' },
                code: `import { registerWidget, Chart } from '@polypanel/react';

// Register custom React widgets referenced from any backend panel
registerWidget('revenue-forecast', ({ data }) => (
    <div className="rounded-xl bg-surface p-5">
        <h3 className="text-sm font-semibold">{data.heading}</h3>
        <Chart widget={data.chart} />
    </div>
));`,
            },
        ],
        highlights: [
            {
                title: '12 Ready-to-Use Inertia Pages',
                desc: 'Dashboard, ListRecords, CreateRecord, EditRecord, ViewRecord, Relation Managers, and full Auth pages.',
                path: '/react/docs',
            },
            {
                title: 'Tailwind CSS Theme & Surface Tokens',
                desc: 'Import @polypanel/react/theme.css and get bg-surface, dynamic --polypanel-primary-* colors, and chart palettes.',
                path: '/react/docs',
            },
            {
                title: 'Zero-Flash Dark Mode & Full RTL',
                desc: 'Logical Tailwind utilities (ms-*, pe-*, text-start) automatically mirror your entire panel for Arabic and RTL locales.',
                path: '/react/docs',
            },
            {
                title: 'Typed Exports & Plugin Hooks',
                desc: 'Build custom pages with Layout, Icon, Chart, useT(), useLanguage(), and registerWidget().',
                path: '/rust/docs/plugins',
            },
        ],
    },
    php: {
        id: 'php',
        name: 'Laravel PHP',
        shortName: 'PHP',
        role: 'Backend Adapter · polypanel/laravel',
        live: true,
        statusLabel: 'Available Now · v0.1',
        routePath: '/php',
        docsPath: '/php/docs',
        installCmd: 'php artisan polypanel:install',
        accentClass: 'tech-accent-php',
        headlinePrefix: 'Filament DX for ',
        headlineAccent: 'Laravel PHP + Inertia.',
        subtitle:
            'Write familiar Eloquent-backed Resources, Forms, Tables, Actions, and Infolists in PHP — rendered with React through Inertia instead of Livewire.',
        primaryCta: { label: 'Get Started with PHP', path: '/php/docs/getting-started' },
        secondaryCta: { label: 'Browse PHP Docs', path: '/php/docs' },
        slides: [
            {
                id: 'php-resource',
                label: 'ProductResource.php',
                filename: 'app/PolyPanel/Resources/ProductResource.php',
                lang: 'php',
                urlPath: 'app.acme.test/admin/products',
                code: `class ProductResource extends Resource
{
    public function model(): string
    {
        return Product::class;
    }

    public function form(Form $form): Form
    {
        return $form->columns(2)->schema([
            TextInput::make('name')->required()->maxLength(255),
            TextInput::make('sku')->label('SKU')->required()->unique(),
            TextInput::make('price')->numeric()->required()->prefix('$'),
            Select::make('status')->options([
                'draft' => 'Draft',
                'published' => 'Published',
            ])->required(),
            Toggle::make('is_featured')->label('Featured'),
        ]);
    }
}`,
            },
        ],
        highlights: [
            {
                title: 'Native Eloquent Integration',
                desc: 'Use your existing Laravel models, relationships, validation rules, and policies directly.',
                path: '/php/docs/resources',
            },
            {
                title: 'Zero Livewire Lock-In',
                desc: 'Keep your Inertia + React frontend stack while enjoying Filament’s clean server-side resource API.',
                path: '/php/docs/getting-started',
            },
            {
                title: 'Shared Canonical JSON Contract',
                desc: 'Emits the exact same JSON schema protocol as Laravel Rust, powering identical UI components and themes.',
                path: '/rust/docs/protocol',
            },
            {
                title: 'Hybrid SchemaEngine',
                desc: 'Compile PHP resources alongside runtime JSON schemas via php artisan polypanel:compile.',
                path: '/php/docs/modules',
            },
        ],
    },
    go: {
        id: 'go',
        name: 'Laravel Go',
        shortName: 'Go',
        role: 'Backend Adapter · polypanel/go',
        live: false,
        statusLabel: 'Coming Soon',
        routePath: '/go',
        docsPath: '/go/docs',
        accentClass: 'tech-accent-go',
        headlinePrefix: 'High-throughput panels for ',
        headlineAccent: 'Go Backends.',
        subtitle:
            'Build fast, compiled Go admin panels using PolyPanel’s canonical JSON schema and Inertia frontend renderers. The Go adapter and documentation are coming soon.',
        primaryCta: { label: 'View Go Status', path: '/go/docs' },
        secondaryCta: { label: 'Explore Rust Today', path: '/rust' },
        slides: [
            {
                id: 'go-resource',
                label: 'product_resource.go',
                filename: 'admin/product_resource.go',
                lang: 'go',
                urlPath: 'app.acme.test/admin/products',
                code: `package admin

import "github.com/polypanel/go/panel"

type ProductResource struct{}

func (ProductResource) TableName() string {
    return "products"
}

func (ProductResource) Form(f *panel.Form) *panel.Form {
    return f.Columns(2).Schema(
        panel.TextInput("name").Required().MaxLength(255),
        panel.TextInput("sku").Label("SKU").Required().Unique(),
        panel.TextInput("price").Numeric().Required().Prefix("$"),
        panel.Toggle("is_featured").Label("Featured"),
    )
}`,
            },
        ],
        highlights: [
            {
                title: 'Idiomatic Go Builders',
                desc: 'Clean, strongly typed Go builders for panels, resources, forms, tables, and infolists.',
            },
            {
                title: 'Single-Binary Speed',
                desc: 'Serve lightweight JSON schema responses with Go’s concurrency and minimal memory footprint.',
            },
            {
                title: 'Identical React & Vue UI',
                desc: 'Zero frontend duplication — every table, filter, form field, and modal comes straight from PolyPanel UI packages.',
                path: '/react',
            },
            {
                title: 'Canonical JSON Protocol',
                desc: 'Implements the same versioned JSON contract documented in the PolyPanel Protocol spec.',
                path: '/rust/docs/protocol',
            },
        ],
    },
    vue: {
        id: 'vue',
        name: 'Vue Renderer',
        shortName: 'Vue',
        role: 'Frontend Package · @polypanel/vue',
        live: false,
        statusLabel: 'Coming Soon',
        routePath: '/vue',
        docsPath: '/vue/docs',
        accentClass: 'tech-accent-vue',
        headlinePrefix: 'Native Vue 3 + Inertia UI for ',
        headlineAccent: 'every PolyPanel backend.',
        subtitle:
            '@polypanel/vue brings PolyPanel’s complete admin interface, Tailwind theme tokens, dark mode, and Arabic RTL support to Vue 3 Composition API apps. Coming soon.',
        primaryCta: { label: 'View Vue Status', path: '/vue/docs' },
        secondaryCta: { label: 'Explore React Today', path: '/react' },
        slides: [
            {
                id: 'vue-page',
                label: 'ListRecords.vue',
                filename: 'resources/js/pages/PolyPanel/ListRecords.vue',
                lang: 'vue',
                urlPath: 'app.acme.test/admin/products',
                code: `<script setup lang="ts">
import { ListRecordsPage } from '@polypanel/vue';
import type { ListPageProps } from '@polypanel/vue';

const props = defineProps<ListPageProps>();
</script>

<template>
    <ListRecordsPage v-bind="props" />
</template>`,
            },
        ],
        highlights: [
            {
                title: 'Vue 3 Composition API',
                desc: 'First-class TypeScript props, composables (useT, useTheme, useLanguage), and clean SFC components.',
            },
            {
                title: 'Same Tailwind Theme & Dark Mode',
                desc: 'Uses the exact same CSS custom properties, surface tokens, and primary color variables as @polypanel/react.',
            },
            {
                title: 'Zero Backend Changes',
                desc: 'Swap between React and Vue on the frontend without changing a single line of Rust, PHP, or Go backend code.',
                path: '/rust/docs/protocol',
            },
            {
                title: 'Full RTL & Custom Pages',
                desc: 'Logical Tailwind utilities, Arabic localization, and custom Vue dashboard widgets out of the box.',
            },
        ],
    },
};

const ALL_TECHS: { id: TechId; label: string; path: string; live: boolean }[] = [
    { id: 'rust', label: 'Rust', path: '/rust', live: true },
    { id: 'php', label: 'PHP', path: '/php', live: true },
    { id: 'go', label: 'Go', path: '/go', live: false },
    { id: 'react', label: 'React', path: '/react', live: true },
    { id: 'vue', label: 'Vue', path: '/vue', live: false },
];

export function TechHome({ tech, onNavigate }: Props) {
    const config = TECH_CONFIGS[tech];
    const [slideIdx, setSlideIdx] = useState(0);
    const [copiedCmd, setCopiedCmd] = useState(false);
    const [copiedCode, setCopiedCode] = useState(false);

    // Reset slide index if out of bounds when switching technologies
    const activeSlide = config.slides[slideIdx] ?? config.slides[0];
    const highlightedCode = useMemo(
        () => highlightCode(activeSlide.code, activeSlide.lang),
        [activeSlide.code, activeSlide.lang]
    );

    const go = (path: string) => (e: React.MouseEvent) => {
        e.preventDefault();
        onNavigate(path);
    };

    function copyInstall() {
        if (!config.installCmd) return;
        navigator.clipboard?.writeText(config.installCmd);
        setCopiedCmd(true);
        setTimeout(() => setCopiedCmd(false), 1600);
    }

    function copyCode() {
        navigator.clipboard?.writeText(activeSlide.code);
        setCopiedCode(true);
        setTimeout(() => setCopiedCode(false), 1600);
    }

    return (
        <div className={`landing-wrap ${config.accentClass}`}>
            <div className="hero-bg-aura tech-aura" aria-hidden="true" />
            <div className="hero-bg-grid" aria-hidden="true" />

            <main className="landing tech-home-main">
                {/* Tech Hero with Co-Branded Logo */}
                <section className="hero-centered tech-hero">
                    <div className="tech-cobrand">
                        <div className="tech-cobrand-logo">
                            <svg width="38" height="38" viewBox="0 0 36 36" fill="none" aria-hidden="true">
                                <defs>
                                    <linearGradient id={`pp-${tech}`} x1="4" y1="2" x2="32" y2="34" gradientUnits="userSpaceOnUse">
                                        <stop stopColor="#FBBF24" />
                                        <stop offset="0.55" stopColor="#F59E0B" />
                                        <stop offset="1" stopColor="#D97706" />
                                    </linearGradient>
                                </defs>
                                <rect x="2" y="2" width="32" height="32" rx="9" fill={`url(#pp-${tech})`} />
                                <path d="M18 9L27 14L18 19L9 14L18 9Z" fill="#FFFFFF" />
                                <path d="M9 18.5L18 23.5L27 18.5" stroke="#FFFFFF" strokeWidth="2.3" strokeLinecap="round" strokeLinejoin="round" opacity="0.88" />
                                <path d="M9 23L18 28L27 23" stroke="#FFFFFF" strokeWidth="2.3" strokeLinecap="round" strokeLinejoin="round" opacity="0.62" />
                            </svg>
                        </div>
                        <span className="tech-cobrand-x" aria-hidden="true">×</span>
                        <div className="tech-cobrand-logo">
                            <TechLogo tech={tech} size={38} />
                        </div>
                    </div>

                    <div className="tech-hero-badges">
                        <span className={`backend-status-pill ${config.live ? 'live' : 'soon'}`}>
                            {config.statusLabel}
                        </span>
                        <span className="coming-soon-path">{config.routePath}</span>
                        <span className="coming-soon-path">{config.role}</span>
                    </div>

                    <h1 className="hero-title">
                        {config.headlinePrefix}
                        <span className="hero-title-accent">{config.headlineAccent}</span>
                    </h1>

                    <p className="hero-subtitle">{config.subtitle}</p>

                    <div className="hero-actions">
                        <a href={config.primaryCta.path} className="btn-primary" onClick={go(config.primaryCta.path)}>
                            {config.primaryCta.label}
                            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4">
                                <path d="M5 12h14M13 5l7 7-7 7" strokeLinecap="round" strokeLinejoin="round" />
                            </svg>
                        </a>
                        <a href={config.secondaryCta.path} className="btn-secondary" onClick={go(config.secondaryCta.path)}>
                            {config.secondaryCta.label}
                        </a>
                    </div>

                    {config.installCmd && (
                        <div className="hero-install-bar">
                            <span className="hero-install-prompt">$</span>
                            <span>{config.installCmd}</span>
                            <button type="button" className="hero-install-copy" onClick={copyInstall}>
                                {copiedCmd ? 'Copied!' : 'Copy'}
                            </button>
                        </div>
                    )}
                </section>

                {/* Showcase / Preview Card */}
                <section className="showcase-section">
                    {config.slides.length > 1 && (
                        <div className="showcase-tabs" role="tablist" aria-label={`${config.name} examples`}>
                            {config.slides.map((slide, idx) => (
                                <button
                                    key={slide.id}
                                    type="button"
                                    role="tab"
                                    aria-selected={idx === slideIdx}
                                    className={`showcase-tab ${idx === slideIdx ? 'active' : ''}`}
                                    onClick={() => setSlideIdx(idx)}
                                >
                                    {slide.label}
                                </button>
                            ))}
                        </div>
                    )}

                    <div className="showcase-stage">
                        <div className={activeSlide.shot ? 'showcase-split' : 'showcase-single'}>
                            {activeSlide.shot && (
                                <div className="showcase-preview-pane">
                                    <div className="browser-frame">
                                        <div className="browser-chrome">
                                            <div className="browser-dots" aria-hidden="true">
                                                <span />
                                                <span />
                                                <span />
                                            </div>
                                            <div className="browser-url">{activeSlide.urlPath}</div>
                                        </div>
                                        <img src={activeSlide.shot.src} alt={activeSlide.shot.alt} />
                                    </div>
                                </div>
                            )}

                            <div className="showcase-code-pane">
                                <div className="showcase-code-header">
                                    <span className="showcase-filename">
                                        <span className="file-dot" />
                                        {activeSlide.filename}
                                    </span>
                                    <button type="button" className="code-copy-btn" onClick={copyCode}>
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

                {/* Highlights Grid */}
                <section className="features-section">
                    <div className="section-header">
                        <div className="section-eyebrow">{config.live ? 'Core Capabilities' : 'Planned Capabilities'}</div>
                        <h2 className="section-title">Built for the {config.name} ecosystem.</h2>
                    </div>

                    <div className="tech-highlights-grid">
                        {config.highlights.map((item) =>
                            item.path ? (
                                <a key={item.title} href={item.path} className="feature-card" onClick={go(item.path)}>
                                    <h3>{item.title}</h3>
                                    <p>{item.desc}</p>
                                    <span className="feature-card-link">Read documentation →</span>
                                </a>
                            ) : (
                                <article key={item.title} className="feature-card">
                                    <h3>{item.title}</h3>
                                    <p>{item.desc}</p>
                                </article>
                            )
                        )}
                    </div>
                </section>

                {/* Switch to Other Technologies */}
                <section className="other-techs-section">
                    <div className="other-techs-card">
                        <div className="other-techs-header">
                            <h3>Explore other PolyPanel technologies</h3>
                            <a href="/" className="showcase-doc-link" onClick={go('/')}>
                                All technologies →
                            </a>
                        </div>
                        <div className="other-techs-row">
                            {ALL_TECHS.map((t) => (
                                <a
                                    key={t.id}
                                    href={t.path}
                                    className={`other-tech-pill ${t.id === tech ? 'active' : ''}`}
                                    onClick={go(t.path)}
                                >
                                    <TechLogo tech={t.id} size={22} />
                                    <span>{t.label}</span>
                                    {!t.live && <span className="soon-tag">Soon</span>}
                                </a>
                            ))}
                        </div>
                    </div>
                </section>
            </main>
        </div>
    );
}
