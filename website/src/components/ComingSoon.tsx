import { TechLogo } from './TechLogo';

export type ComingSoonTarget = 'php' | 'go' | 'vue';

type Props = {
    target: ComingSoonTarget;
    onNavigate: (path: string) => void;
};

const TARGET_INFO: Record<
    ComingSoonTarget,
    {
        name: string;
        category: string;
        slugPath: string;
        pkg: string;
        tagline: string;
        description: string;
        highlights: string[];
        primaryCta: { label: string; path: string };
        secondaryCta: { label: string; path: string };
    }
> = {
    php: {
        name: 'Laravel PHP',
        category: 'Backend Adapter',
        slugPath: '/php/docs',
        pkg: 'polypanel/laravel',
        tagline: 'Filament-style admin panels for Laravel PHP with Inertia & React — no Livewire required.',
        description:
            'Dedicated documentation for the Laravel PHP adapter is currently being finalized. It shares the exact same Canonical JSON Protocol and frontend renderers as Laravel Rust.',
        highlights: [
            'Fluent Resource, Form, Table, and Infolist PHP builders backed by Eloquent models.',
            'Native Laravel validation, policies, relationships, and queued CSV imports/exports.',
            'Hybrid SchemaEngine compilation (php artisan polypanel:compile) with runtime module support.',
        ],
        primaryCta: { label: 'Explore Rust Documentation', path: '/rust/docs' },
        secondaryCta: { label: 'View JSON Protocol', path: '/rust/docs/protocol' },
    },
    go: {
        name: 'Laravel Go',
        category: 'Backend Adapter',
        slugPath: '/go/docs',
        pkg: 'polypanel/go',
        tagline: 'High-throughput Go admin panels powered by the shared PolyPanel JSON schema.',
        description:
            'The Laravel Go backend adapter and its documentation are currently on our roadmap. It will emit the same canonical Inertia props consumed by @polypanel/react and @polypanel/vue.',
        highlights: [
            'Idiomatic Go builders for panels, resources, forms, tables, and infolists.',
            'Zero frontend rewrites — reuses the full PolyPanel component library and themes.',
            'Versioned SchemaEngine contract for seamless cross-backend parity.',
        ],
        primaryCta: { label: 'Explore Rust Documentation', path: '/rust/docs' },
        secondaryCta: { label: 'View JSON Protocol', path: '/rust/docs/protocol' },
    },
    vue: {
        name: 'Vue Renderer',
        category: 'Frontend Package',
        slugPath: '/vue/docs',
        pkg: '@polypanel/vue',
        tagline: 'Native Vue 3 + Inertia admin panel pages built on the canonical PolyPanel JSON contract.',
        description:
            'The Vue 3 frontend package is coming soon. Just like @polypanel/react, it reads pure Inertia props so any PolyPanel backend works out of the box without changing backend code.',
        highlights: [
            'Full Vue 3 Composition API pages: Dashboard, ListRecords, CreateRecord, EditRecord, ViewRecord, and Auth.',
            'Shared Tailwind CSS theme variables, dark mode, Arabic RTL mirroring, and translation helpers.',
            'Custom page layouts, widget registration, and plugin render hooks tailored for Vue apps.',
        ],
        primaryCta: { label: 'Explore React Documentation', path: '/react/docs' },
        secondaryCta: { label: 'Explore Rust Docs', path: '/rust/docs' },
    },
};

export function ComingSoon({ target, onNavigate }: Props) {
    const info = TARGET_INFO[target];

    const go = (path: string) => (e: React.MouseEvent) => {
        e.preventDefault();
        onNavigate(path);
    };

    return (
        <div className="landing-wrap">
            <div className="hero-bg-aura" aria-hidden="true" />
            <div className="hero-bg-grid" aria-hidden="true" />

            <main className="coming-soon-page">
                <div className="coming-soon-card">
                    <div className="coming-soon-logo-row">
                        <TechLogo tech={target} size={42} />
                        <div className="coming-soon-badges" style={{ marginBottom: 0 }}>
                            <span className="coming-soon-status">
                                <span className="status-pulse" />
                                Coming Soon
                            </span>
                            <span className="coming-soon-path">{info.slugPath}</span>
                            <span className="coming-soon-path">{info.category}</span>
                        </div>
                    </div>

                    <h1 className="coming-soon-title">{info.name} Documentation</h1>
                    <p className="coming-soon-tagline">{info.tagline}</p>
                    <p className="coming-soon-desc">{info.description}</p>

                    <div className="coming-soon-box">
                        <div className="coming-soon-box-header">
                            <span>What&apos;s coming in</span>
                            <code>{info.pkg}</code>
                        </div>
                        <ul className="coming-soon-list">
                            {info.highlights.map((item) => (
                                <li key={item}>
                                    <span className="arch-check">✓</span>
                                    <span>{item}</span>
                                </li>
                            ))}
                        </ul>
                    </div>

                    <div className="coming-soon-actions">
                        <a href={info.primaryCta.path} className="btn-primary" onClick={go(info.primaryCta.path)}>
                            {info.primaryCta.label}
                            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4">
                                <path d="M5 12h14M13 5l7 7-7 7" strokeLinecap="round" strokeLinejoin="round" />
                            </svg>
                        </a>
                        <a href={info.secondaryCta.path} className="btn-secondary" onClick={go(info.secondaryCta.path)}>
                            {info.secondaryCta.label}
                        </a>
                        <a href="/" className="btn-secondary" onClick={go('/')}>
                            Back to Home
                        </a>
                    </div>
                </div>
            </main>
        </div>
    );
}
