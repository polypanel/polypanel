import type { Backend, NavGroup } from '../navigation';

type Props = {
    groups: NavGroup[];
    backend: Backend;
    activeId: string;
    mobileOpen: boolean;
    onNavigate: (hash: string) => void;
    onCloseMobile: () => void;
};

export function Sidebar({ groups, backend, activeId, mobileOpen, onNavigate, onCloseMobile }: Props) {
    return (
        <aside className={`docs-sidebar ${mobileOpen ? 'mobile-open' : ''}`} aria-label="Documentation navigation">
            {groups.map((group) => (
                <div key={group.title} className="sidebar-group">
                    <h4 className="sidebar-group-title">{group.title}</h4>
                    <ul className="sidebar-list">
                        {group.items.map((item) => {
                            const targetBackend = item.backend ?? backend;
                            const id = `${targetBackend}/${item.slug}`;
                            const href = `#/docs/${id}`;
                            const active = activeId === id;
                            return (
                                <li key={id}>
                                    <a
                                        href={href}
                                        className={`sidebar-link ${active ? 'active' : ''}`}
                                        onClick={(e) => {
                                            e.preventDefault();
                                            onNavigate(href);
                                            onCloseMobile();
                                        }}
                                    >
                                        {item.label}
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
