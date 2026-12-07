import { useState } from 'react';
import type { Backend } from '../navigation';

type Props = {
    backend: Backend;
    onBackendChange: (backend: Backend) => void;
    onNavigate: (hash: string) => void;
};

const PHP_EXAMPLE = `class ProductResource extends Resource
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

    public function table(Table $table): Table
    {
        return $table->columns([
            TextColumn::make('name')->searchable()->sortable(),
            TextColumn::make('price')->money('USD')->sortable(),
            SelectColumn::make('status')->options(['draft' => 'Draft', 'published' => 'Published']),
            ToggleColumn::make('is_featured')->label('Featured'),
        ]);
    }
}`;

const RUST_EXAMPLE = `pub struct ProductResource;

impl Resource for ProductResource {
    fn model_table(&self) -> &str {
        "products"
    }

    fn form(&self, form: Form) -> Form {
        form.columns(2).schema([
            TextInput::make("name").required().max_length(255),
            TextInput::make("sku").label("SKU").required().unique(),
            TextInput::make("price").numeric().required().prefix("$"),
            Select::make("status")
                .options([("draft", "Draft"), ("published", "Published")])
                .required(),
            Toggle::make("is_featured").label("Featured"),
        ])
    }

    fn table(&self, table: Table) -> Table {
        table.columns([
            TextColumn::make("name").searchable().sortable(),
            TextColumn::make("price").money("USD").sortable(),
            TextColumn::make("status").colors([("draft", "gray"), ("published", "success")]),
            IconColumn::make("is_featured").boolean(),
        ])
    }
}`;

export function Landing({ backend, onBackendChange, onNavigate }: Props) {
    const [copied, setCopied] = useState(false);
    const code = backend === 'php' ? PHP_EXAMPLE : RUST_EXAMPLE;

    function copyCode() {
        navigator.clipboard?.writeText(code);
        setCopied(true);
        setTimeout(() => setCopied(false), 1600);
    }

    return (
        <main className="landing">
            <section className="hero">
                <div>
                    <div className="hero-eyebrow">Filament DX · Inertia + React · Multi-Backend</div>
                    <h1 className="hero-title">Admin panels without Livewire lock-in.</h1>
                    <p className="hero-subtitle">
                        Define resources, forms, tables, and widgets in <strong>Laravel PHP</strong> or{' '}
                        <strong>Laravel Rust</strong> with a fluent Filament-style API. PolyPanel compiles them to one
                        canonical JSON contract and renders every page with React and Inertia.
                    </p>
                    <div className="hero-actions">
                        <a
                            href={`#/docs/${backend}/getting-started`}
                            className="btn-primary"
                            onClick={(e) => {
                                e.preventDefault();
                                onNavigate(`#/docs/${backend}/getting-started`);
                            }}
                        >
                            Get Started
                            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2">
                                <path d="M5 12h14M13 5l7 7-7 7" strokeLinecap="round" strokeLinejoin="round" />
                            </svg>
                        </a>
                        <a
                            href="#/docs/rust/PLAN"
                            className="btn-secondary"
                            onClick={(e) => {
                                e.preventDefault();
                                onNavigate('#/docs/rust/PLAN');
                            }}
                        >
                            Read Master Plan
                        </a>
                    </div>
                </div>

                <div className="hero-code-card">
                    <div className="hero-code-tabs">
                        <div className="hero-code-tab-group">
                            <button
                                type="button"
                                className={`hero-code-tab ${backend === 'php' ? 'active' : ''}`}
                                onClick={() => onBackendChange('php')}
                            >
                                ProductResource.php
                            </button>
                            <button
                                type="button"
                                className={`hero-code-tab ${backend === 'rust' ? 'active' : ''}`}
                                onClick={() => onBackendChange('rust')}
                            >
                                products.rs
                            </button>
                        </div>
                        <button type="button" className="code-copy-btn" onClick={copyCode}>
                            {copied ? 'Copied' : 'Copy'}
                        </button>
                    </div>
                    <pre>
                        <code>{code}</code>
                    </pre>
                </div>
            </section>

            <section className="showcase-section">
                <div className="showcase-frame">
                    <img src="/screenshots/list.png" alt="PolyPanel list table interface" />
                </div>
            </section>

            <section className="features-grid">
                <article className="feature-card">
                    <h3>One Frontend, Any Backend</h3>
                    <p>
                        Pages in <code>@polypanel/react</code> read pure Inertia JSON props — the exact same UI serves
                        Laravel PHP, Laravel Rust, and upcoming Go backends.
                    </p>
                </article>
                <article className="feature-card">
                    <h3>Hybrid SchemaEngine</h3>
                    <p>
                        Register traditional Filament-style Resources in code, or compile declarative JSON schemas with
                        <code>polypanel:compile</code> for versioned runtime modules.
                    </p>
                </article>
                <article className="feature-card">
                    <h3>Built for Visual Builders</h3>
                    <p>
                        SHA-256 hash deduplication, version rollback, and automatic source protection pave the way for
                        visual module building and AI co-pilot workflows.
                    </p>
                </article>
            </section>
        </main>
    );
}
