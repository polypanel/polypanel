import { useEffect, useMemo, useRef, useState } from 'react';
import { findNavGroup } from '../navigation';
import type { DocPage, DocsTech } from '../types';

type Props = {
    open: boolean;
    pages: DocPage[];
    /** The documentation being read, whose pages come first. */
    tech: DocsTech;
    onClose: () => void;
    onSelect: (page: DocPage, anchor?: string) => void;
};

type SearchMatch = {
    page: DocPage;
    groupTitle: string;
    matchedHeading?: { id: string; text: string };
};

function groupTitle(page: DocPage): string {
    const language = page.tech === 'php' ? 'PHP' : 'Rust';
    return `${language} · ${findNavGroup(page.tech, page.slug)?.title ?? 'Documentation'}`;
}

export function SearchModal({ open, pages, tech, onClose, onSelect }: Props) {
    const [query, setQuery] = useState('');
    const [selectedIdx, setSelectedIdx] = useState(0);
    const inputRef = useRef<HTMLInputElement>(null);

    useEffect(() => {
        if (open) {
            setQuery('');
            setSelectedIdx(0);
            setTimeout(() => inputRef.current?.focus(), 10);
        }
    }, [open]);

    const results = useMemo<SearchMatch[]>(() => {
        const q = query.trim().toLowerCase();
        if (!q) {
            return pages.filter((page) => page.tech === tech).slice(0, 8).map((page) => ({
                page,
                groupTitle: groupTitle(page),
            }));
        }

        const scored: { match: SearchMatch; score: number }[] = [];

        for (const page of pages) {
            const titleLower = page.title.toLowerCase();
            const slugLower = page.slug.toLowerCase();
            const excerptLower = page.excerpt.toLowerCase();
            const matchedHeading = page.headings.find((h) => h.text.toLowerCase().includes(q));

            let score = 0;
            if (titleLower === q || slugLower === q) score = 100;
            else if (titleLower.includes(q)) score = 70;
            else if (matchedHeading) score = 50;
            else if (excerptLower.includes(q)) score = 30;

            if (score > 0) {
                if (page.tech === tech) score += 5;
                scored.push({
                    score,
                    match: {
                        page,
                        groupTitle: groupTitle(page),
                        matchedHeading,
                    },
                });
            }
        }

        return scored
            .sort((a, b) => b.score - a.score)
            .slice(0, 12)
            .map((s) => s.match);
    }, [pages, query, tech]);

    useEffect(() => {
        setSelectedIdx(0);
    }, [query]);

    useEffect(() => {
        if (!open) return;
        const onKey = (e: KeyboardEvent) => {
            if (e.key === 'Escape') {
                onClose();
            } else if (e.key === 'ArrowDown') {
                e.preventDefault();
                setSelectedIdx((prev) => (results.length ? (prev + 1) % results.length : 0));
            } else if (e.key === 'ArrowUp') {
                e.preventDefault();
                setSelectedIdx((prev) => (results.length ? (prev - 1 + results.length) % results.length : 0));
            } else if (e.key === 'Enter' && results[selectedIdx]) {
                e.preventDefault();
                const chosen = results[selectedIdx];
                onSelect(chosen.page, chosen.matchedHeading?.id);
                onClose();
            }
        };
        window.addEventListener('keydown', onKey);
        return () => window.removeEventListener('keydown', onKey);
    }, [open, onClose, onSelect, results, selectedIdx]);

    if (!open) return null;

    return (
        <div className="modal-backdrop" onClick={onClose}>
            <div
                className="search-modal"
                onClick={(e) => e.stopPropagation()}
                role="dialog"
                aria-modal="true"
                aria-label="Search documentation"
            >
                <div className="search-input-row">
                    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2">
                        <circle cx="11" cy="11" r="7" />
                        <path d="M20 20l-3.5-3.5" strokeLinecap="round" />
                    </svg>
                    <input
                        ref={inputRef}
                        type="text"
                        className="search-input"
                        placeholder="Search docs (forms, tables, tenancy, schema engine)..."
                        value={query}
                        onChange={(e) => setQuery(e.target.value)}
                    />
                    <span className="search-kbd">ESC</span>
                    <button type="button" className="search-close" onClick={onClose} aria-label="Close search">
                        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                            <path d="M6 6l12 12M18 6L6 18" strokeLinecap="round" />
                        </svg>
                    </button>
                </div>

                <div className="search-results">
                    {results.length === 0 ? (
                        <div className="search-empty">No matching documentation pages found for &ldquo;{query}&rdquo;.</div>
                    ) : (
                        results.map((item, idx) => (
                            <button
                                key={`${item.page.id}-${item.matchedHeading?.id ?? 'root'}`}
                                type="button"
                                className={`search-item ${idx === selectedIdx ? 'selected' : ''}`}
                                onMouseEnter={() => setSelectedIdx(idx)}
                                onClick={() => {
                                    onSelect(item.page, item.matchedHeading?.id);
                                    onClose();
                                }}
                            >
                                <span className="search-item-meta">
                                    {item.groupTitle}
                                    {item.matchedHeading ? ` · # ${item.matchedHeading.text}` : ''}
                                </span>
                                <span className="search-item-title">{item.page.title}</span>
                                <span className="search-item-excerpt">{item.page.excerpt}</span>
                            </button>
                        ))
                    )}
                </div>

                <div className="search-footer">
                    <div className="search-hints">
                        <span><span className="search-kbd">↑</span> <span className="search-kbd">↓</span> navigate</span>
                        <span><span className="search-kbd">↵</span> open</span>
                    </div>
                    <span>{results.length} results</span>
                </div>
            </div>
        </div>
    );
}
