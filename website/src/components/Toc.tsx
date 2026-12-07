import { useEffect, useState } from 'react';
import type { HeadingItem } from '../types';

type Props = {
    headings: HeadingItem[];
};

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
            { rootMargin: '-80px 0px -70% 0px', threshold: 0.1 }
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
        </aside>
    );
}
