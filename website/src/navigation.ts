export type NavIconName = 'rocket' | 'panel' | 'form' | 'table' | 'bolt' | 'cpu' | 'map';

export type NavItem = {
    slug: string;
    label: string;
    badge?: string;
};

export type NavGroup = {
    id: string;
    title: string;
    icon: NavIconName;
    items: NavItem[];
};

export const DOCS_NAV: NavGroup[] = [
    {
        id: 'getting-started',
        title: 'Getting Started',
        icon: 'rocket',
        items: [
            { slug: 'introduction', label: 'Introduction' },
            { slug: 'getting-started', label: 'Installation' },
        ],
    },
    {
        id: 'panel-builder',
        title: 'Panel Builder',
        icon: 'panel',
        items: [
            { slug: 'panels', label: 'Configuration & Auth' },
            { slug: 'tenancy', label: 'Multi-Tenancy' },
            { slug: 'resources', label: 'Resources' },
            { slug: 'dashboard', label: 'Dashboard & Widgets' },
            { slug: 'custom-pages', label: 'Custom Pages' },
        ],
    },
    {
        id: 'forms-tables',
        title: 'Forms & Tables',
        icon: 'table',
        items: [
            { slug: 'forms', label: 'Form Builder' },
            { slug: 'tables', label: 'Table Builder' },
            { slug: 'imports', label: 'CSV Imports' },
            { slug: 'infolists', label: 'Infolist Builder' },
        ],
    },
    {
        id: 'actions-notifications',
        title: 'Actions & Alerts',
        icon: 'bolt',
        items: [
            { slug: 'actions', label: 'Actions & Modals' },
            { slug: 'notifications', label: 'Notifications' },
        ],
    },
    {
        id: 'architecture',
        title: 'Engine & Extensions',
        icon: 'cpu',
        items: [
            { slug: 'engine', label: 'Schema Engine', badge: 'New' },
            { slug: 'protocol', label: 'JSON Protocol' },
            { slug: 'plugins', label: 'Plugins' },
            { slug: 'frontend', label: 'React Package' },
            { slug: 'testing', label: 'Testing' },
        ],
    },
    {
        id: 'project',
        title: 'Project',
        icon: 'map',
        items: [
            { slug: 'PLAN', label: 'Master Plan' },
            { slug: 'roadmap', label: 'Roadmap' },
            { slug: 'releasing', label: 'Releasing' },
        ],
    },
];

export function findNavGroupForSlug(slug: string): NavGroup | undefined {
    return DOCS_NAV.find((group) => group.items.some((item) => item.slug === slug));
}
