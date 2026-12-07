export type Backend = 'php' | 'rust';

export type NavGroup = {
    title: string;
    items: { slug: string; label: string; backend?: Backend }[];
};

export const PHP_NAV: NavGroup[] = [
    {
        title: 'Getting Started',
        items: [
            { slug: 'introduction', label: 'Introduction' },
            { slug: 'getting-started', label: 'Installation & Setup' },
        ],
    },
    {
        title: 'Building Panels',
        items: [
            { slug: 'panels', label: 'Panels & Dashboard' },
            { slug: 'resources', label: 'Resources & Eloquent' },
            { slug: 'forms', label: 'Forms & Validation' },
            { slug: 'tables', label: 'Tables & Filters' },
            { slug: 'infolists', label: 'View Pages & Infolists' },
        ],
    },
    {
        title: 'Engine & Architecture',
        items: [
            { slug: 'engine', label: 'Schema Engine', backend: 'rust' },
            { slug: 'PLAN', label: 'Master Plan', backend: 'rust' },
            { slug: 'roadmap', label: 'Laravel Roadmap' },
        ],
    },
];

export const RUST_NAV: NavGroup[] = [
    {
        title: 'Getting Started',
        items: [
            { slug: 'introduction', label: 'Introduction' },
            { slug: 'getting-started', label: 'Installation & Setup' },
        ],
    },
    {
        title: 'Building Panels',
        items: [
            { slug: 'panels', label: 'Panels & Auth' },
            { slug: 'tenancy', label: 'Multi-Tenancy' },
            { slug: 'resources', label: 'Resources' },
            { slug: 'forms', label: 'Forms' },
            { slug: 'tables', label: 'Tables' },
            { slug: 'imports', label: 'CSV Imports' },
            { slug: 'infolists', label: 'View Pages & Infolists' },
            { slug: 'actions', label: 'Actions' },
            { slug: 'notifications', label: 'Notifications' },
            { slug: 'dashboard', label: 'Dashboard Widgets' },
            { slug: 'custom-pages', label: 'Custom Pages' },
        ],
    },
    {
        title: 'Engine & Extensions',
        items: [
            { slug: 'engine', label: 'Schema Engine' },
            { slug: 'plugins', label: 'Plugins' },
            { slug: 'frontend', label: 'React Package' },
            { slug: 'testing', label: 'Testing' },
        ],
    },
    {
        title: 'Project',
        items: [
            { slug: 'PLAN', label: 'Master Plan' },
            { slug: 'roadmap', label: 'Roadmap' },
            { slug: 'releasing', label: 'Releasing' },
        ],
    },
];
