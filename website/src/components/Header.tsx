import type { Backend } from '../navigation';

type Props = {
    backend: Backend;
    isDocs: boolean;
    dark: boolean;
    onBackendChange: (backend: Backend) => void;
    onNavigate: (hash: string) => void;
    onOpenSearch: () => void;
    onToggleTheme: () => void;
    onToggleMobileNav: () => void;
};

export function Header({
    backend,
    isDocs,
    dark,
    onBackendChange,
    onNavigate,
    onOpenSearch,
    onToggleTheme,
    onToggleMobileNav,
}: Props) {
    return (
        <header className="site-header">
            <div className="header-inner">
                <div className="header-left">
                    {isDocs && (
                        <button
                            type="button"
                            className="icon-btn mobile-menu-btn"
                            onClick={onToggleMobileNav}
                            aria-label="Toggle navigation"
                        >
                            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                                <path d="M4 6h16M4 12h16M4 18h16" strokeLinecap="round" />
                            </svg>
                        </button>
                    )}

                    <a
                        href="#/"
                        className="brand-link"
                        onClick={(e) => {
                            e.preventDefault();
                            onNavigate('#/');
                        }}
                    >
                        <span className="brand-mark">P</span>
                        <span>PolyPanel</span>
                        <span className="version-tag">v0.1</span>
                    </a>
                </div>

                <div className="header-center">
                    <div className="backend-switcher" role="tablist" aria-label="Select backend">
                        <button
                            type="button"
                            role="tab"
                            aria-selected={backend === 'php'}
                            className={`backend-tab ${backend === 'php' ? 'active' : ''}`}
                            onClick={() => onBackendChange('php')}
                        >
                            Laravel PHP
                        </button>
                        <button
                            type="button"
                            role="tab"
                            aria-selected={backend === 'rust'}
                            className={`backend-tab ${backend === 'rust' ? 'active' : ''}`}
                            onClick={() => onBackendChange('rust')}
                        >
                            Laravel Rust
                        </button>
                    </div>
                </div>

                <div className="header-right">
                    <a
                        href={`#/docs/${backend}/introduction`}
                        className={`nav-link ${isDocs ? 'active' : ''}`}
                        onClick={(e) => {
                            e.preventDefault();
                            onNavigate(`#/docs/${backend}/introduction`);
                        }}
                    >
                        Docs
                    </a>

                    <button type="button" className="search-trigger" onClick={onOpenSearch}>
                        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                            <circle cx="11" cy="11" r="7" />
                            <path d="M20 20l-3.5-3.5" strokeLinecap="round" />
                        </svg>
                        <span>Search</span>
                        <span className="search-kbd">⌘K</span>
                    </button>

                    <button
                        type="button"
                        className="icon-btn"
                        onClick={onToggleTheme}
                        aria-label="Toggle color theme"
                        title={dark ? 'Switch to light mode' : 'Switch to dark mode'}
                    >
                        {dark ? (
                            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                                <circle cx="12" cy="12" r="4" />
                                <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" strokeLinecap="round" />
                            </svg>
                        ) : (
                            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                                <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z" strokeLinecap="round" strokeLinejoin="round" />
                            </svg>
                        )}
                    </button>

                    <a
                        href="https://github.com/polypanel/polypanel"
                        target="_blank"
                        rel="noreferrer"
                        className="icon-btn"
                        aria-label="GitHub repository"
                    >
                        <svg width="17" height="17" viewBox="0 0 24 24" fill="currentColor">
                            <path d="M12 2C6.477 2 2 6.484 2 12.017c0 4.425 2.865 8.18 6.839 9.504.5.092.682-.217.682-.483 0-.237-.008-.868-.013-1.703-2.782.605-3.369-1.343-3.369-1.343-.454-1.158-1.11-1.466-1.11-1.466-.908-.62.069-.608.069-.608 1.003.07 1.53 1.032 1.53 1.032.892 1.53 2.341 1.088 2.91.832.092-.647.35-1.088.636-1.338-2.22-.253-4.555-1.113-4.555-4.951 0-1.093.39-1.988 1.029-2.688-.103-.253-.446-1.272.098-2.65 0 0 .84-.27 2.75 1.026A9.564 9.564 0 0112 6.844c.85.004 1.705.115 2.504.337 1.909-1.296 2.747-1.027 2.747-1.027.546 1.379.202 2.398.1 2.651.64.7 1.028 1.595 1.028 2.688 0 3.848-2.339 4.695-4.566 4.943.359.309.678.92.678 1.855 0 1.338-.012 2.419-.012 2.747 0 .268.18.58.688.482A10.019 10.019 0 0022 12.017C22 6.484 17.522 2 12 2z" />
                        </svg>
                    </a>
                </div>
            </div>
        </header>
    );
}
