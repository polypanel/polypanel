import { useEffect, useRef } from 'react';
import type { NavGroup } from '../navigation';
import type { DocsTech } from '../types';
import type { ActiveSection } from './Header';
import { DocsNavGroups } from './Sidebar';
import { TechLogo, type TechId } from './TechLogo';

type Props = {
    open: boolean;
    section: ActiveSection;
    docsHref: string;
    docsTech: DocsTech;
    /** Documentation groups, only passed while a docs page is showing. */
    groups?: NavGroup[];
    activeId?: string;
    onNavigate: (path: string) => void;
    onClose: () => void;
};

type TechLink = { id: TechId; label: string; soon?: boolean };

const BACKENDS: TechLink[] = [
    { id: 'rust', label: 'Rust' },
    { id: 'php', label: 'PHP' },
    { id: 'go', label: 'Go', soon: true },
];

const FRONTENDS: TechLink[] = [
    { id: 'react', label: 'React' },
    { id: 'vue', label: 'Vue', soon: true },
];

/** Keep in sync with the "compact header" breakpoint in styles/index.css. */
const DESKTOP_QUERY = '(min-width: 1101px)';

/** Navigation drawer for small screens. A native modal dialog traps focus and closes on Escape. */
export function MobileNav({ open, section, docsHref, docsTech, groups, activeId, onNavigate, onClose }: Props) {
    const dialogRef = useRef<HTMLDialogElement>(null);

    useEffect(() => {
        const dialog = dialogRef.current;
        if (!dialog) return;
        if (open && !dialog.open) dialog.showModal();
        else if (!open && dialog.open) dialog.close();
    }, [open]);

    useEffect(() => {
        const desktop = window.matchMedia(DESKTOP_QUERY);
        const onChange = () => {
            if (desktop.matches) onClose();
        };
        desktop.addEventListener('change', onChange);
        return () => desktop.removeEventListener('change', onChange);
    }, [onClose]);

    const go = (path: string) => (e: React.MouseEvent) => {
        e.preventDefault();
        onNavigate(path);
    };

    const techLinks = (title: string, links: TechLink[]) => (
        <nav className="mobile-nav-section" aria-label={title}>
            <h4 className="sidebar-group-title">{title}</h4>
            <div className="mobile-nav-techs">
                {links.map((tech) => (
                    <a
                        key={tech.id}
                        href={`/${tech.id}`}
                        className={`other-tech-pill ${section === tech.id ? 'active' : ''}`}
                        onClick={go(`/${tech.id}`)}
                    >
                        <TechLogo tech={tech.id} size={18} />
                        <span>{tech.label}</span>
                        {tech.soon && <span className="soon-tag">Soon</span>}
                    </a>
                ))}
            </div>
        </nav>
    );

    return (
        <dialog
            ref={dialogRef}
            id="mobile-nav"
            className="mobile-nav"
            aria-label="Site navigation"
            onClose={onClose}
            onClick={(e) => {
                // The panel fills the dialog, so a click on the dialog itself is on its backdrop.
                if (e.target === e.currentTarget) onClose();
            }}
        >
            {open && (
                <div className="mobile-nav-panel">
                    <div className="mobile-nav-top">
                        <a href="/" className="brand-link" onClick={go('/')}>
                            PolyPanel
                        </a>
                        <button type="button" className="icon-btn" onClick={onClose} aria-label="Close navigation">
                            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                                <path d="M6 6l12 12M18 6L6 18" strokeLinecap="round" />
                            </svg>
                        </button>
                    </div>

                    <div className="mobile-nav-body">
                        {techLinks('Backends', BACKENDS)}
                        {techLinks('Frontends', FRONTENDS)}

                        {groups ? (
                            <nav aria-label="Documentation">
                                <DocsNavGroups
                                    tech={docsTech}
                                    groups={groups}
                                    activeId={activeId ?? ''}
                                    onNavigate={onNavigate}
                                />
                            </nav>
                        ) : (
                            <a href={docsHref} className="btn-primary mobile-nav-docs" onClick={go(docsHref)}>
                                Read the docs
                            </a>
                        )}

                        <a
                            href="https://github.com/polypanel/polypanel"
                            target="_blank"
                            rel="noreferrer"
                            className="sidebar-link"
                        >
                            GitHub repository ↗
                        </a>
                    </div>
                </div>
            )}
        </dialog>
    );
}
