import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import docsData from './generated/docs.json';
import { Header } from './components/Header';
import { Landing } from './components/Landing';
import { SearchModal } from './components/SearchModal';
import { Sidebar } from './components/Sidebar';
import { Toc } from './components/Toc';
import { PHP_NAV, RUST_NAV, type Backend } from './navigation';
import type { DocPage, DocsManifest } from './types';

const manifest = docsData as DocsManifest;

function parseHash(hash: string): { mode: 'landing' } | { mode: 'docs'; backend: Backend; slug: string; anchor?: string } {
    const clean = hash.replace(/^#/, '');
    if (!clean || clean === '/') {
        return { mode: 'landing' };
    }
    const [pathPart, anchor] = clean.split('#');
    const match = pathPart.match(/^\/docs\/(php|rust)\/([^/?#]+)/);
    if (match) {
        return { mode: 'docs', backend: match[1] as Backend, slug: match[2], anchor };
    }
    return { mode: 'landing' };
}

export function App() {
    const [hash, setHash] = useState<string>(() => window.location.hash || '#/');
    const [backend, setBackend] = useState<Backend>(() => {
        const parsed = parseHash(window.location.hash || '#/');
        if (parsed.mode === 'docs') return parsed.backend;
        return (localStorage.getItem('polypanel.docs.backend') as Backend) || 'php';
    });
    const [dark, setDark] = useState<boolean>(() => document.documentElement.classList.contains('dark'));
    const [searchOpen, setSearchOpen] = useState(false);
    const [mobileNavOpen, setMobileNavOpen] = useState(false);
    const articleRef = useRef<HTMLDivElement>(null);

    const route = useMemo(() => parseHash(hash), [hash]);
    const pagesById = useMemo(() => {
        const map = new Map<string, DocPage>();
        for (const p of manifest.pages) map.set(p.id, p);
        return map;
    }, []);

    useEffect(() => {
        const onHashChange = () => setHash(window.location.hash || '#/');
        window.addEventListener('hashchange', onHashChange);
        return () => window.removeEventListener('hashchange', onHashChange);
    }, []);

    useEffect(() => {
        const onKeyDown = (e: KeyboardEvent) => {
            if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
                e.preventDefault();
                setSearchOpen((prev) => !prev);
            }
        };
        window.addEventListener('keydown', onKeyDown);
        return () => window.removeEventListener('keydown', onKeyDown);
    }, []);

    const navigate = useCallback((nextHash: string) => {
        window.location.hash = nextHash;
        setHash(nextHash);
        const parsed = parseHash(nextHash);
        if (parsed.mode === 'docs') {
            setBackend(parsed.backend);
            localStorage.setItem('polypanel.docs.backend', parsed.backend);
            if (!parsed.anchor) {
                window.scrollTo({ top: 0, behavior: 'instant' as ScrollBehavior });
            } else {
                setTimeout(() => document.getElementById(parsed.anchor!)?.scrollIntoView({ behavior: 'smooth' }), 40);
            }
        } else {
            window.scrollTo({ top: 0, behavior: 'instant' as ScrollBehavior });
        }
    }, []);

    const handleBackendChange = useCallback(
        (next: Backend) => {
            setBackend(next);
            localStorage.setItem('polypanel.docs.backend', next);
            if (route.mode === 'docs') {
                const candidate = `${next}/${route.slug}`;
                const targetSlug = pagesById.has(candidate) ? route.slug : 'introduction';
                navigate(`#/docs/${next}/${targetSlug}`);
            }
        },
        [navigate, pagesById, route]
    );

    const toggleTheme = useCallback(() => {
        setDark((prev) => {
            const next = !prev;
            document.documentElement.classList.toggle('dark', next);
            localStorage.setItem('polypanel.docs.theme', next ? 'dark' : 'light');
            return next;
        });
    }, []);

    const activePage = useMemo(() => {
        if (route.mode !== 'docs') return null;
        return pagesById.get(`${route.backend}/${route.slug}`) ?? pagesById.get(`${route.backend}/introduction`) ?? null;
    }, [pagesById, route]);

    // Wire copy buttons inside rendered markdown code blocks.
    useEffect(() => {
        const root = articleRef.current;
        if (!root) return;
        const onClick = (e: MouseEvent) => {
            const target = e.target as HTMLElement;
            if (target.dataset.copy === 'true') {
                const code = target.closest('.code-block')?.querySelector('code')?.textContent ?? '';
                navigator.clipboard?.writeText(code);
                target.textContent = 'Copied';
                setTimeout(() => {
                    target.textContent = 'Copy';
                }, 1500);
            }
        };
        root.addEventListener('click', onClick);
        return () => root.removeEventListener('click', onClick);
    }, [activePage?.id]);

    const navGroups = backend === 'php' ? PHP_NAV : RUST_NAV;
    const flatNav = useMemo(
        () =>
            navGroups.flatMap((g) =>
                g.items.map((item) => ({
                    id: `${item.backend ?? backend}/${item.slug}`,
                    label: item.label,
                }))
            ),
        [backend, navGroups]
    );

    const currentIdx = activePage ? flatNav.findIndex((item) => item.id === activePage.id) : -1;
    const prevItem = currentIdx > 0 ? flatNav[currentIdx - 1] : null;
    const nextItem = currentIdx >= 0 && currentIdx < flatNav.length - 1 ? flatNav[currentIdx + 1] : null;

    return (
        <>
            <Header
                backend={backend}
                isDocs={route.mode === 'docs'}
                dark={dark}
                onBackendChange={handleBackendChange}
                onNavigate={navigate}
                onOpenSearch={() => setSearchOpen(true)}
                onToggleTheme={toggleTheme}
                onToggleMobileNav={() => setMobileNavOpen((prev) => !prev)}
            />

            {route.mode === 'landing' ? (
                <Landing backend={backend} onBackendChange={handleBackendChange} onNavigate={navigate} />
            ) : activePage ? (
                <div className="docs-shell">
                    <Sidebar
                        groups={navGroups}
                        backend={backend}
                        activeId={activePage.id}
                        mobileOpen={mobileNavOpen}
                        onNavigate={navigate}
                        onCloseMobile={() => setMobileNavOpen(false)}
                    />

                    <main className="docs-main">
                        <article className="docs-article" ref={articleRef}>
                            <div className="docs-kicker">
                                {activePage.backend === 'php' ? 'Laravel PHP' : 'Laravel Rust'} Documentation
                            </div>
                            <h1 className="docs-title">{activePage.title}</h1>

                            <div className="prose" dangerouslySetInnerHTML={{ __html: activePage.html }} />

                            <nav className="docs-pager" aria-label="Pagination">
                                {prevItem ? (
                                    <a
                                        href={`#/docs/${prevItem.id}`}
                                        className="pager-card"
                                        onClick={(e) => {
                                            e.preventDefault();
                                            navigate(`#/docs/${prevItem.id}`);
                                        }}
                                    >
                                        <span className="pager-label">← Previous</span>
                                        <span className="pager-title">{prevItem.label}</span>
                                    </a>
                                ) : (
                                    <div />
                                )}

                                {nextItem ? (
                                    <a
                                        href={`#/docs/${nextItem.id}`}
                                        className="pager-card next"
                                        onClick={(e) => {
                                            e.preventDefault();
                                            navigate(`#/docs/${nextItem.id}`);
                                        }}
                                    >
                                        <span className="pager-label">Next →</span>
                                        <span className="pager-title">{nextItem.label}</span>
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
                onSelect={(page) => navigate(`#/docs/${page.id}`)}
            />
        </>
    );
}
