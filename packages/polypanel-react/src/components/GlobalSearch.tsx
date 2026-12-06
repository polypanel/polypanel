import { router } from '@inertiajs/react';
import { type KeyboardEvent, useEffect, useRef, useState } from 'react';

import { useT } from './i18n';
import { Icon } from './Icon';

type Result = {
    label: string;
    icon: string;
    url: string;
    items: { title: string; details: { label: string; value: string }[]; url: string }[];
};

/** The top bar's search across every resource's globally searchable attributes. */
export function GlobalSearch({ url }: { url: string }) {
    const t = useT();
    const [query, setQuery] = useState('');
    const [results, setResults] = useState<Result[] | null>(null);
    const [active, setActive] = useState(0);
    const [open, setOpen] = useState(false);
    const input = useRef<HTMLInputElement>(null);

    // Focus with "/" or Ctrl/⌘+K, as in most admin panels.
    useEffect(() => {
        function focus(event: globalThis.KeyboardEvent) {
            const typing = event.target instanceof HTMLElement && (event.target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(event.target.tagName));
            if ((event.key === 'k' && (event.metaKey || event.ctrlKey)) || (event.key === '/' && !typing)) {
                event.preventDefault();
                input.current?.focus();
            }
        }
        window.addEventListener('keydown', focus);
        return () => window.removeEventListener('keydown', focus);
    }, []);

    useEffect(() => {
        const term = query.trim();
        if (!term) {
            setResults(null);
            return;
        }
        const controller = new AbortController();
        const timer = setTimeout(() => {
            fetch(`${url}?q=${encodeURIComponent(term)}`, { headers: { Accept: 'application/json' }, signal: controller.signal, credentials: 'same-origin' })
                .then((response) => (response.ok ? response.json() : { results: [] }))
                .then((body: { results: Result[] }) => {
                    setResults(body.results);
                    setActive(0);
                })
                .catch(() => {});
        }, 250);
        return () => {
            clearTimeout(timer);
            controller.abort();
        };
    }, [query, url]);

    const items = (results ?? []).flatMap((group) => group.items);

    function go(target: string) {
        setOpen(false);
        setQuery('');
        input.current?.blur();
        router.visit(target);
    }

    function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
        if (event.key === 'ArrowDown') {
            event.preventDefault();
            setActive((index) => Math.min(index + 1, items.length - 1));
        } else if (event.key === 'ArrowUp') {
            event.preventDefault();
            setActive((index) => Math.max(index - 1, 0));
        } else if (event.key === 'Enter' && items[active]) {
            event.preventDefault();
            go(items[active].url);
        } else if (event.key === 'Escape') {
            setOpen(false);
            input.current?.blur();
        }
    }

    let position = -1;

    return (
        <div className="relative w-full max-w-md">
            <Icon name="magnifying-glass" className="pointer-events-none absolute top-1/2 start-3 size-4 -translate-y-1/2 text-gray-400" />
            <input
                ref={input}
                type="search"
                value={query}
                placeholder={t('Search')}
                aria-label={t('Global search')}
                role="combobox"
                aria-expanded={open && results !== null}
                aria-controls="polypanel-global-search"
                onChange={(event) => {
                    setQuery(event.target.value);
                    setOpen(true);
                }}
                onFocus={() => setOpen(true)}
                onBlur={() => setTimeout(() => setOpen(false), 150)}
                onKeyDown={onKeyDown}
                className="block w-full rounded-lg border-0 bg-gray-50 py-2 pe-12 ps-9 text-sm text-gray-950 ring-1 ring-gray-200 ring-inset placeholder:text-gray-400 focus:bg-surface focus:outline-none focus:ring-2 focus:ring-(--polypanel-primary-600)"
            />
            {!query && <kbd className="pointer-events-none absolute top-1/2 end-3 hidden -translate-y-1/2 rounded border border-gray-200 px-1.5 text-[11px] font-medium text-gray-400 sm:block">/</kbd>}
            {open && results !== null && (
                <div id="polypanel-global-search" role="listbox" className="absolute inset-x-0 top-full z-50 mt-2 max-h-[28rem] overflow-y-auto rounded-xl bg-surface p-2 shadow-lg ring-1 ring-gray-950/10">
                    {results.length === 0 ? (
                        <p className="px-3 py-6 text-center text-sm text-gray-500">{t('No results for “:query”.', { query: query.trim() })}</p>
                    ) : (
                        results.map((group) => (
                            <div key={group.url} className="py-1">
                                <p className="flex items-center gap-2 px-3 py-1.5 text-xs font-semibold tracking-wide text-gray-500 uppercase">
                                    <Icon name={group.icon} className="size-4" />
                                    {t(group.label)}
                                </p>
                                {group.items.map((item) => {
                                    position += 1;
                                    const index = position;
                                    return (
                                        <button
                                            key={item.url}
                                            type="button"
                                            role="option"
                                            aria-selected={index === active}
                                            onMouseEnter={() => setActive(index)}
                                            onMouseDown={(event) => event.preventDefault()}
                                            onClick={() => go(item.url)}
                                            className={`block w-full rounded-lg px-3 py-2 text-start ${index === active ? 'bg-gray-50' : ''}`}
                                        >
                                            <span className="block text-sm font-medium text-gray-950">{item.title}</span>
                                            {item.details.length > 0 && (
                                                <span className="mt-0.5 block text-xs text-gray-500">
                                                    {item.details.map((detail) => `${detail.label}: ${detail.value}`).join(' · ')}
                                                </span>
                                            )}
                                        </button>
                                    );
                                })}
                            </div>
                        ))
                    )}
                </div>
            )}
        </div>
    );
}
