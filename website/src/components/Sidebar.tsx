import type { NavGroup, NavIconName } from '../navigation';

type Props = {
    groups: NavGroup[];
    activeId: string;
    bannerLabel: string;
    bannerPath: string;
    mobileOpen: boolean;
    onNavigate: (path: string) => void;
    onCloseMobile: () => void;
};

export function rustDocPath(slug: string): string {
    if (slug === 'introduction') return '/rust/docs';
    if (slug === 'frontend') return '/react/docs';
    return `/rust/docs/${slug}`;
}

function GroupIcon({ name }: { name: NavIconName }) {
    switch (name) {
        case 'rocket':
            return (
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.1">
                    <path d="M4.5 16.5c-1.5 1.26-2 5-2 5s3.74-.5 5-2c.71-.84.7-2.13-.09-2.91a2.18 2.18 0 0 0-2.91-.09z" />
                    <path d="M12 15l-3-3a22 22 0 0 1 2-3.95A12.88 12.88 0 0 1 22 2c0 2.72-.78 7.5-6 11a22.35 22.35 0 0 1-4 2z" />
                </svg>
            );
        case 'panel':
            return (
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.1">
                    <rect x="3" y="3" width="18" height="18" rx="3" />
                    <path d="M9 3v18" />
                </svg>
            );
        case 'table':
        case 'form':
            return (
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.1">
                    <rect x="3" y="4" width="18" height="16" rx="2" />
                    <path d="M3 10h18M9 4v16" />
                </svg>
            );
        case 'bolt':
            return (
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.1">
                    <polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2" />
                </svg>
            );
        case 'cpu':
            return (
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.1">
                    <rect x="4" y="4" width="16" height="16" rx="2" />
                    <rect x="9" y="9" width="6" height="6" />
                </svg>
            );
        case 'map':
            return (
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.1">
                    <polygon points="1 6 1 22 8 18 16 22 23 18 23 2 16 6 8 2 1 6" />
                    <line x1="8" y1="2" x2="8" y2="18" />
                    <line x1="16" y1="6" x2="16" y2="22" />
                </svg>
            );
    }
}

export function Sidebar({
    groups,
    activeId,
    bannerLabel,
    bannerPath,
    mobileOpen,
    onNavigate,
    onCloseMobile,
}: Props) {
    return (
        <aside className={`docs-sidebar ${mobileOpen ? 'mobile-open' : ''}`} aria-label="Documentation navigation">
            <div className="sidebar-backend-banner">
                <span className="sidebar-backend-label">{bannerLabel}</span>
                <span className="sidebar-backend-path">{bannerPath}</span>
            </div>

            {groups.map((group) => (
                <div key={group.id} className="sidebar-group">
                    <div className="sidebar-group-header">
                        <span className="sidebar-group-icon" aria-hidden="true">
                            <GroupIcon name={group.icon} />
                        </span>
                        <h4 className="sidebar-group-title">{group.title}</h4>
                    </div>
                    <ul className="sidebar-list">
                        {group.items.map((item) => {
                            const href = rustDocPath(item.slug);
                            const active = activeId === item.slug;
                            return (
                                <li key={item.slug}>
                                    <a
                                        href={href}
                                        className={`sidebar-link ${active ? 'active' : ''}`}
                                        onClick={(e) => {
                                            e.preventDefault();
                                            onNavigate(href);
                                            onCloseMobile();
                                        }}
                                    >
                                        <span>{item.label}</span>
                                        {item.badge && <span className="sidebar-badge">{item.badge}</span>}
                                    </a>
                                </li>
                            );
                        })}
                    </ul>
                </div>
            ))}
        </aside>
    );
}
