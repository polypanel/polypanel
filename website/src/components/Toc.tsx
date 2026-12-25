import { useEffect, useState } from 'react';
import type { HeadingItem } from '../types';

type Props = {
    headings: HeadingItem[];
};

/** Collapsible table of contents shown above the article when the right column is hidden. */
export function MobileToc({ headings }: Props) {
    if (headings.length === 0) return null;

    return (
        <details className="mobile-toc">
            <summary>On this page</summary>
            <ul className="toc-list">
                {headings.map((h) => (
                    <li key={h.id}>
                        <a
                            href={`#${h.id}`}
                            className={`toc-link level-${h.level}`}
                            onClick={(e) => {
                                e.preventDefault();
                                // Collapse first: it moves the headings the page is about to scroll to.
                                e.currentTarget.closest('details')?.removeAttribute('open');
                                document.getElementById(h.id)?.scrollIntoView({ behavior: 'smooth', block: 'start' });
                            }}
                        >
                            {h.text}
                        </a>
                    </li>
                ))}
            </ul>
        </details>
    );
}

export function Toc({ headings }: Props) {
    const [activeId, setActiveId] = useState<string>(headings[0]?.id ?? '');

    useEffect(() => {
        if (headings.length === 0) return;
        setActiveId(headings[0].id);

        const observer = new IntersectionObserver(
            (entries) => {
                for (const entry of entries) {
                    if (entry.isIntersecting) {
                        setActiveId(entry.target.id);
                        break;
                    }
                }
            },
            { rootMargin: '-84px 0px -70% 0px', threshold: 0.1 }
        );

        for (const h of headings) {
            const el = document.getElementById(h.id);
            if (el) observer.observe(el);
        }

        return () => observer.disconnect();
    }, [headings]);

    if (headings.length === 0) return <aside className="docs-toc" />;

    return (
        <aside className="docs-toc" aria-label="On this page">
            <h4 className="toc-title">On this page</h4>
            <ul className="toc-list">
                {headings.map((h) => (
                    <li key={h.id}>
                        <a
                            href={`#${h.id}`}
                            className={`toc-link level-${h.level} ${activeId === h.id ? 'active' : ''}`}
                            onClick={(e) => {
                                e.preventDefault();
                                const target = document.getElementById(h.id);
                                if (target) {
                                    target.scrollIntoView({ behavior: 'smooth', block: 'start' });
                                    setActiveId(h.id);
                                }
                            }}
                        >
                            {h.text}
                        </a>
                    </li>
                ))}
            </ul>

            <button
                type="button"
                className="toc-top-btn"
                onClick={() => window.scrollTo({ top: 0, behavior: 'smooth' })}
            >
                <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2">
                    <path d="M12 19V5M5 12l7-7 7 7" strokeLinecap="round" strokeLinejoin="round" />
                </svg>
                Back to top
            </button>
        </aside>
    );
}
