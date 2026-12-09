import { TechLogo } from './TechLogo';

export type ActiveSection = 'landing' | 'rust' | 'php' | 'go' | 'react' | 'vue';

type Props = {
    section: ActiveSection;
    isDocs: boolean;
    dark: boolean;
    onNavigate: (path: string) => void;
    onOpenSearch: () => void;
    onToggleTheme: () => void;
    onToggleMobileNav: () => void;
};

export function Header({
    section,
    isDocs,
    dark,
    onNavigate,
    onOpenSearch,
    onToggleTheme,
    onToggleMobileNav,
}: Props) {
    const go = (path: string) => (e: React.MouseEvent) => {
        e.preventDefault();
        onNavigate(path);
    };

    const docsHref =
        section === 'react'
            ? '/react/docs'
            : section === 'php'
              ? '/php/docs'
              : section === 'go'
                ? '/go/docs'
                : section === 'vue'
                  ? '/vue/docs'
                  : '/rust/docs';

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

                    <a href="/" className="brand-link" onClick={go('/')}>
                        <svg className="brand-logo" viewBox="0 0 36 36" fill="none" aria-hidden="true">
                            <defs>
                                <linearGradient id="pp-amber" x1="4" y1="2" x2="32" y2="34" gradientUnits="userSpaceOnUse">
                                    <stop stopColor="#FBBF24" />
                                    <stop offset="0.55" stopColor="#F59E0B" />
                                    <stop offset="1" stopColor="#D97706" />
                                </linearGradient>
                            </defs>
                            <rect x="2" y="2" width="32" height="32" rx="9" fill="url(#pp-amber)" />
                            <path d="M18 9L27 14L18 19L9 14L18 9Z" fill="#FFFFFF" />
                            <path d="M9 18.5L18 23.5L27 18.5" stroke="#FFFFFF" strokeWidth="2.3" strokeLinecap="round" strokeLinejoin="round" opacity="0.88" />
                            <path d="M9 23L18 28L27 23" stroke="#FFFFFF" strokeWidth="2.3" strokeLinecap="round" strokeLinejoin="round" opacity="0.62" />
                        </svg>
                        <span>PolyPanel</span>
                        <span className="version-pill">v0.1</span>
                    </a>

                    <div className="header-switchers">
                        <nav className="backend-switcher-nav" aria-label="Backend technologies">
                            <a
                                href="/rust"
                                className={`backend-pill ${section === 'rust' ? 'active' : ''}`}
                                onClick={go('/rust')}
                            >
                                <TechLogo tech="rust" size={16} />
                                <span>Rust</span>
                            </a>
                            <a
                                href="/php"
                                className={`backend-pill ${section === 'php' ? 'active' : ''}`}
                                onClick={go('/php')}
                            >
                                <TechLogo tech="php" size={16} />
                                <span>PHP</span>
                                <span className="soon-tag">Soon</span>
                            </a>
                            <a
                                href="/go"
                                className={`backend-pill ${section === 'go' ? 'active' : ''}`}
                                onClick={go('/go')}
                            >
                                <TechLogo tech="go" size={16} />
                                <span>Go</span>
                                <span className="soon-tag">Soon</span>
                            </a>
                        </nav>

                        <span className="header-divider" aria-hidden="true" />

                        <nav className="backend-switcher-nav frontend-switcher-nav" aria-label="Frontend technologies">
                            <a
                                href="/react"
                                className={`backend-pill ${section === 'react' ? 'active' : ''}`}
                                onClick={go('/react')}
                            >
                                <TechLogo tech="react" size={16} />
                                <span>React</span>
                            </a>
                            <a
                                href="/vue"
                                className={`backend-pill ${section === 'vue' ? 'active' : ''}`}
                                onClick={go('/vue')}
                            >
                                <TechLogo tech="vue" size={16} />
                                <span>Vue</span>
                                <span className="soon-tag">Soon</span>
                            </a>
                        </nav>
                    </div>
                </div>

                <div className="header-right">
                    <a
                        href={docsHref}
                        className={`nav-link header-docs-link ${isDocs ? 'active' : ''}`}
                        onClick={go(docsHref)}
                    >
                        Docs
                    </a>

                    <button type="button" className="search-trigger" onClick={onOpenSearch} aria-label="Search documentation">
                        <span className="search-trigger-left">
                            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                                <circle cx="11" cy="11" r="7" />
                                <path d="M20 20l-3.5-3.5" strokeLinecap="round" />
                            </svg>
                            <span className="search-trigger-label">Search docs...</span>
                        </span>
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
                        title="GitHub"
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
