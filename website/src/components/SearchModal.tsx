import { useEffect, useMemo, useRef, useState } from 'react';
import type { DocPage } from '../types';

type Props = {
    open: boolean;
    pages: DocPage[];
    onClose: () => void;
    onSelect: (page: DocPage) => void;
};

export function SearchModal({ open, pages, onClose, onSelect }: Props) {
    const [query, setQuery] = useState('');
    const inputRef = useRef<HTMLInputElement>(null);

    useEffect(() => {
        if (open) {
            setQuery('');
            setTimeout(() => inputRef.current?.focus(), 10);
        }
    }, [open]);

    useEffect(() => {
        if (!open) return;
        const onKey = (e: KeyboardEvent) => {
            if (e.key === 'Escape') onClose();
        };
        window.addEventListener('keydown', onKey);
        return () => window.removeEventListener('keydown', onKey);
    }, [open, onClose]);

    const results = useMemo(() => {
        const q = query.trim().toLowerCase();
        if (!q) return pages.slice(0, 8);
        return pages
            .filter(
                (p) =>
                    p.title.toLowerCase().includes(q) ||
                    p.excerpt.toLowerCase().includes(q) ||
                    p.headings.some((h) => h.text.toLowerCase().includes(q))
            )
            .slice(0, 12);
    }, [pages, query]);

    if (!open) return null;

    return (
        <div className="modal-backdrop" onClick={onClose}>
            <div className="search-modal" onClick={(e) => e.stopPropagation()} role="dialog" aria-label="Search documentation">
                <div className="search-input-row">
                    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                        <circle cx="11" cy="11" r="7" />
                        <path d="M20 20l-3.5-3.5" strokeLinecap="round" />
                    </svg>
                    <input
                        ref={inputRef}
                        type="text"
                        className="search-input"
                        placeholder="Search docs (forms, tables, schema engine, tenancy)..."
                        value={query}
                        onChange={(e) => setQuery(e.target.value)}
                    />
                    <span className="search-kbd">ESC</span>
                </div>

                <div className="search-results">
                    {results.length === 0 ? (
                        <div className="search-empty">No matching documentation pages found.</div>
                    ) : (
                        results.map((page) => (
                            <button
                                key={page.id}
                                type="button"
                                className="search-item"
                                onClick={() => {
                                    onSelect(page);
                                    onClose();
                                }}
                            >
                                <span className="search-item-meta">
                                    {page.backend === 'php' ? 'Laravel PHP' : 'Laravel Rust'} · {page.slug}
                                </span>
                                <span className="search-item-title">{page.title}</span>
                                <span className="search-item-excerpt">{page.excerpt}</span>
                            </button>
                        ))
                    )}
                </div>
            </div>
        </div>
    );
}
