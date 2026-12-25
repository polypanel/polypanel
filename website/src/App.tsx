import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import docsData from './generated/docs.json';
import { ComingSoon, type ComingSoonTarget } from './components/ComingSoon';
import { Header, type ActiveSection } from './components/Header';
import { Landing } from './components/Landing';
import { MobileNav } from './components/MobileNav';
import { SearchModal } from './components/SearchModal';
import { Sidebar, rustDocPath } from './components/Sidebar';
import { TechHome } from './components/TechHome';
import type { TechId } from './components/TechLogo';
import { MobileToc, Toc } from './components/Toc';
import { DOCS_NAV, findNavGroupForSlug } from './navigation';
import type { DocPage, DocsManifest } from './types';

const manifest = docsData as DocsManifest;

type Route =
    | { mode: 'landing' }
    | { mode: 'tech-home'; tech: TechId }
    | { mode: 'rust-docs'; slug: string }
    | { mode: 'react-docs' }
    | { mode: 'coming-soon'; target: ComingSoonTarget };

function normalizeLegacyHash(): string | null {
    const hash = window.location.hash;
    if (!hash.startsWith('#/')) return null;

    const clean = hash.slice(1);
    const [pathPart, anchor] = clean.split('#');
    const suffix = anchor ? `#${anchor}` : '';

    if (pathPart === '/' || pathPart === '') return '/';
    if (/^\/docs\/php(?:\/.*)?$/.test(pathPart)) return `/php/docs${suffix}`;
    if (/^\/docs\/go(?:\/.*)?$/.test(pathPart)) return `/go/docs${suffix}`;
    if (/^\/docs\/vue(?:\/.*)?$/.test(pathPart)) return `/vue/docs${suffix}`;
    if (/^\/docs\/react(?:\/.*)?$/.test(pathPart)) return `/react/docs${suffix}`;

    const rustMatch = pathPart.match(/^\/docs\/(?:rust\/)?([^/?#]+)/);
    if (rustMatch) {
        const slug = rustMatch[1];
        return `${rustDocPath(slug)}${suffix}`;
    }
    return '/';
}

function parsePathname(pathname: string): Route {
    const trimmed = pathname.replace(/\/+$/, '') || '/';

    if (trimmed === '/') {
        return { mode: 'landing' };
    }

    // Dedicated home pages for every technology
    if (trimmed === '/rust') return { mode: 'tech-home', tech: 'rust' };
    if (trimmed === '/php') return { mode: 'tech-home', tech: 'php' };
    if (trimmed === '/go') return { mode: 'tech-home', tech: 'go' };
    if (trimmed === '/react') return { mode: 'tech-home', tech: 'react' };
    if (trimmed === '/vue') return { mode: 'tech-home', tech: 'vue' };

    // Coming soon documentation routes
    if (trimmed === '/php/docs' || trimmed.startsWith('/php/docs/')) {
        return { mode: 'coming-soon', target: 'php' };
    }
    if (trimmed === '/go/docs' || trimmed.startsWith('/go/docs/')) {
        return { mode: 'coming-soon', target: 'go' };
    }
    if (trimmed === '/vue/docs' || trimmed.startsWith('/vue/docs/')) {
        return { mode: 'coming-soon', target: 'vue' };
    }

    // React documentation
    if (trimmed === '/react/docs' || trimmed.startsWith('/react/docs/')) {
        return { mode: 'react-docs' };
    }

    // Rust documentation
    if (trimmed === '/rust/docs') {
        return { mode: 'rust-docs', slug: 'introduction' };
    }
    const rustMatch = trimmed.match(/^\/rust\/docs\/([^/?#]+)/);
    if (rustMatch) {
        return { mode: 'rust-docs', slug: rustMatch[1] };
    }

    // Legacy /docs/<slug> fallback -> treat as Rust docs
    const legacyDocs = trimmed.match(/^\/docs(?:\/([^/?#]+))?/);
    if (legacyDocs) {
        return { mode: 'rust-docs', slug: legacyDocs[1] || 'introduction' };
    }

    return { mode: 'landing' };
}

export function App() {
    const [pathname, setPathname] = useState<string>(() => {
        const migrated = normalizeLegacyHash();
        if (migrated) {
            window.history.replaceState(null, '', migrated);
            return window.location.pathname;
        }
        return window.location.pathname || '/';
    });
    const [dark, setDark] = useState<boolean>(() => document.documentElement.classList.contains('dark'));
    const [searchOpen, setSearchOpen] = useState(false);
    const [mobileNavOpen, setMobileNavOpen] = useState(false);
    const [lightboxImg, setLightboxImg] = useState<{ src: string; alt: string } | null>(null);
    const articleRef = useRef<HTMLDivElement>(null);

    const route = useMemo(() => parsePathname(pathname), [pathname]);

    const pagesById = useMemo(() => {
        const map = new Map<string, DocPage>();
        for (const p of manifest.pages) map.set(p.id, p);
        return map;
    }, []);

    useEffect(() => {
        const onPopState = () => {
            setPathname(window.location.pathname || '/');
            setMobileNavOpen(false);
        };
        window.addEventListener('popstate', onPopState);
        return () => window.removeEventListener('popstate', onPopState);
    }, []);

    useEffect(() => {
        const onKeyDown = (e: KeyboardEvent) => {
            if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
                e.preventDefault();
                setMobileNavOpen(false);
                setSearchOpen((prev) => !prev);
            } else if (e.key === 'Escape' && lightboxImg) {
                setLightboxImg(null);
            }
        };
        window.addEventListener('keydown', onKeyDown);
        return () => window.removeEventListener('keydown', onKeyDown);
    }, [lightboxImg]);

    const navigate = useCallback((target: string) => {
        const [rawPath, anchor] = target.split('#');
        const nextPath = rawPath || '/';
        const fullUrl = anchor ? `${nextPath}#${anchor}` : nextPath;

        if (window.location.pathname + window.location.hash !== fullUrl) {
            window.history.pushState(null, '', fullUrl);
        }
        setPathname(nextPath);
        setMobileNavOpen(false);

        if (anchor) {
            setTimeout(() => document.getElementById(anchor)?.scrollIntoView({ behavior: 'smooth' }), 50);
        } else {
            window.scrollTo({ top: 0, behavior: 'instant' as ScrollBehavior });
        }
    }, []);

    const closeMobileNav = useCallback(() => setMobileNavOpen(false), []);

    const toggleTheme = useCallback(() => {
        setDark((prev) => {
            const next = !prev;
            document.documentElement.classList.toggle('dark', next);
            localStorage.setItem('polypanel.docs.theme', next ? 'dark' : 'light');
            return next;
        });
    }, []);

    const activePage = useMemo(() => {
        if (route.mode === 'react-docs') {
            return pagesById.get('frontend') ?? null;
        }
        if (route.mode === 'rust-docs') {
            return pagesById.get(route.slug) ?? pagesById.get('introduction') ?? null;
        }
        return null;
    }, [pagesById, route]);

    const activeGroup = useMemo(
        () => (activePage ? findNavGroupForSlug(activePage.slug) : undefined),
        [activePage]
    );

    const isDocsMode = route.mode === 'rust-docs' || route.mode === 'react-docs';

    // Scroll to initial heading anchor if present in URL hash on page load.
    useEffect(() => {
        if (isDocsMode && window.location.hash) {
            const id = window.location.hash.slice(1);
            if (id) {
                setTimeout(() => document.getElementById(id)?.scrollIntoView({ behavior: 'smooth' }), 60);
            }
        }
    }, [activePage?.id, isDocsMode]);

    // Update document title dynamically per route.
    useEffect(() => {
        if (route.mode === 'landing') {
            document.title = 'PolyPanel — Accelerated Admin Panels for Laravel Rust & React';
        } else if (route.mode === 'tech-home') {
            const titles: Record<TechId, string> = {
                rust: 'PolyPanel for Laravel Rust — Admin Panels in Rust',
                react: 'PolyPanel React (@polypanel/react) — Inertia Admin UI',
                php: 'PolyPanel for Laravel PHP (Coming Soon)',
                go: 'PolyPanel for Laravel Go (Coming Soon)',
                vue: 'PolyPanel Vue (@polypanel/vue) (Coming Soon)',
            };
            document.title = titles[route.tech];
        } else if (route.mode === 'react-docs') {
            document.title = 'React Package (@polypanel/react) — PolyPanel Docs';
        } else if (route.mode === 'coming-soon') {
            const names: Record<ComingSoonTarget, string> = {
                php: 'Laravel PHP Docs (Coming Soon) — PolyPanel',
                go: 'Laravel Go Docs (Coming Soon) — PolyPanel',
                vue: 'Vue Renderer Docs (Coming Soon) — PolyPanel',
            };
            document.title = names[route.target];
        } else if (activePage) {
            document.title = `${activePage.title} — PolyPanel Rust Docs`;
        }
    }, [activePage, route]);

    // Wire copy buttons, internal markdown links, and image zoom lightbox inside rendered prose.
    useEffect(() => {
        const root = articleRef.current;
        if (!root) return;
        const onClick = (e: MouseEvent) => {
            const target = e.target as HTMLElement;

            if (target.dataset.copy === 'true') {
                const code = target.closest('.code-block')?.querySelector('code')?.textContent ?? '';
                navigator.clipboard?.writeText(code);
                target.textContent = 'Copied!';
                setTimeout(() => {
                    target.textContent = 'Copy';
                }, 1500);
                return;
            }

            if (target.tagName === 'IMG') {
                const img = target as HTMLImageElement;
                setLightboxImg({ src: img.src, alt: img.alt || 'Documentation screenshot' });
                return;
            }

            const anchor = target.closest('a');
            if (anchor) {
                const href = anchor.getAttribute('href');
                if (
                    href &&
                    (href.startsWith('/rust') ||
                        href.startsWith('/php') ||
                        href.startsWith('/go') ||
                        href.startsWith('/react') ||
                        href.startsWith('/vue'))
                ) {
                    if (!e.metaKey && !e.ctrlKey && !e.shiftKey && !e.altKey) {
                        e.preventDefault();
                        navigate(href);
                    }
                }
            }
        };
        root.addEventListener('click', onClick);
        return () => root.removeEventListener('click', onClick);
    }, [activePage?.id, navigate]);

    const flatNav = useMemo(
        () =>
            DOCS_NAV.flatMap((g) =>
                g.items.map((item) => ({
                    slug: item.slug,
                    label: item.label,
                    groupTitle: g.title,
                }))
            ),
        []
    );

    const currentIdx = activePage ? flatNav.findIndex((item) => item.slug === activePage.slug) : -1;
    const prevItem = currentIdx > 0 ? flatNav[currentIdx - 1] : null;
    const nextItem = currentIdx >= 0 && currentIdx < flatNav.length - 1 ? flatNav[currentIdx + 1] : null;

    const section: ActiveSection =
        route.mode === 'landing'
            ? 'landing'
            : route.mode === 'tech-home'
              ? route.tech
              : route.mode === 'rust-docs'
                ? 'rust'
                : route.mode === 'react-docs'
                  ? 'react'
                  : route.target;

    const docsHref = section === 'landing' ? '/rust/docs' : `/${section}/docs`;

    return (
        <>
            <Header
                section={section}
                isDocs={isDocsMode}
                dark={dark}
                onNavigate={navigate}
                onOpenSearch={() => setSearchOpen(true)}
                onToggleTheme={toggleTheme}
                docsHref={docsHref}
                mobileNavOpen={mobileNavOpen}
                onOpenMobileNav={() => setMobileNavOpen(true)}
            />

            <MobileNav
                open={mobileNavOpen}
                section={section}
                docsHref={docsHref}
                groups={isDocsMode ? DOCS_NAV : undefined}
                activeId={activePage?.slug}
                onNavigate={navigate}
                onClose={closeMobileNav}
            />

            {route.mode === 'landing' ? (
                <Landing onNavigate={navigate} />
            ) : route.mode === 'tech-home' ? (
                <TechHome key={route.tech} tech={route.tech} onNavigate={navigate} />
            ) : route.mode === 'coming-soon' ? (
                <ComingSoon target={route.target} onNavigate={navigate} />
            ) : activePage ? (
                <div className="docs-shell">
                    <Sidebar
                        groups={DOCS_NAV}
                        activeId={activePage.slug}
                        bannerLabel={route.mode === 'react-docs' ? 'React UI' : 'Laravel Rust'}
                        bannerPath={route.mode === 'react-docs' ? '/react/docs' : '/rust/docs'}
                        onNavigate={navigate}
                    />

                    <main className="docs-main">
                        <article className="docs-article" ref={articleRef}>
                            <nav className="docs-breadcrumb" aria-label="Breadcrumb">
                                <a
                                    href={route.mode === 'react-docs' ? '/react' : '/rust'}
                                    onClick={(e) => {
                                        e.preventDefault();
                                        navigate(route.mode === 'react-docs' ? '/react' : '/rust');
                                    }}
                                >
                                    {route.mode === 'react-docs' ? 'React' : 'Rust'}
                                </a>
                                <span className="docs-breadcrumb-sep">/</span>
                                <a
                                    href={route.mode === 'react-docs' ? '/react/docs' : '/rust/docs'}
                                    onClick={(e) => {
                                        e.preventDefault();
                                        navigate(route.mode === 'react-docs' ? '/react/docs' : '/rust/docs');
                                    }}
                                >
                                    Docs
                                </a>
                                {activeGroup && (
                                    <>
                                        <span className="docs-breadcrumb-sep">/</span>
                                        <span>{activeGroup.title}</span>
                                    </>
                                )}
                                <span className="docs-breadcrumb-sep">/</span>
                                <span className="docs-breadcrumb-current">{activePage.title}</span>
                            </nav>

                            <header className="docs-header-row">
                                <h1 className="docs-title">{activePage.title}</h1>
                                <div className="docs-meta">
                                    <span className="docs-meta-item">
                                        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                                            <circle cx="12" cy="12" r="10" />
                                            <polyline points="12 6 12 12 16 14" />
                                        </svg>
                                        {activePage.readingMinutes} min read
                                    </span>
                                    <a
                                        className="docs-meta-item"
                                        href={`https://github.com/polypanel/polypanel/blob/main/${activePage.sourcePath}`}
                                        target="_blank"
                                        rel="noreferrer"
                                    >
                                        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                                            <path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7" />
                                            <path d="M18.5 2.5a2.12 2.12 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z" />
                                        </svg>
                                        Edit on GitHub
                                    </a>
                                </div>
                            </header>

                            <MobileToc key={activePage.id} headings={activePage.headings} />

                            <div className="prose" dangerouslySetInnerHTML={{ __html: activePage.html }} />

                            <nav className="docs-pager" aria-label="Pagination">
                                {prevItem ? (
                                    <a
                                        href={rustDocPath(prevItem.slug)}
                                        className="pager-card"
                                        onClick={(e) => {
                                            e.preventDefault();
                                            navigate(rustDocPath(prevItem.slug));
                                        }}
                                    >
                                        <span className="pager-label">← Previous</span>
                                        <span className="pager-title">{prevItem.label}</span>
                                        <span className="pager-group">{prevItem.groupTitle}</span>
                                    </a>
                                ) : (
                                    <div />
                                )}

                                {nextItem ? (
                                    <a
                                        href={rustDocPath(nextItem.slug)}
                                        className="pager-card next"
                                        onClick={(e) => {
                                            e.preventDefault();
                                            navigate(rustDocPath(nextItem.slug));
                                        }}
                                    >
                                        <span className="pager-label">Next →</span>
                                        <span className="pager-title">{nextItem.label}</span>
                                        <span className="pager-group">{nextItem.groupTitle}</span>
                                    </a>
                                ) : (
                                    <div />
                                )}
                            </nav>
                        </article>
                    </main>

                    <Toc headings={activePage.headings} />
                </div>
            ) : null}

            <SearchModal
                open={searchOpen}
                pages={manifest.pages}
                onClose={() => setSearchOpen(false)}
                onSelect={(page, anchor) => {
                    const base = page.slug === 'frontend' ? '/react/docs' : rustDocPath(page.slug);
                    navigate(anchor ? `${base}#${anchor}` : base);
                }}
            />

            {lightboxImg && (
                <div
                    className="lightbox-backdrop"
                    onClick={() => setLightboxImg(null)}
                    role="dialog"
                    aria-modal="true"
                    aria-label={lightboxImg.alt}
                >
                    <img className="lightbox-img" src={lightboxImg.src} alt={lightboxImg.alt} />
                </div>
            )}
        </>
    );
}
