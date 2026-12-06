import { router } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import type { Column } from '../types';
import { xsrfToken } from './endpoint';
import { useT } from './i18n';

type Props = {
    column: Column;
    value: unknown;
    /** The row's URL, as `/admin/products/4`. */
    url: string;
    label: string;
};

type Status = { state: 'idle' } | { state: 'saving' } | { state: 'saved' } | { state: 'error'; message: string };

/** Save one cell, and answer with the value the server stored. */
async function save(url: string, name: string, value: unknown): Promise<{ value: unknown } | { error: string }> {
    const response = await fetch(`${url}/columns/${encodeURIComponent(name)}`, {
        method: 'PATCH',
        headers: {
            'Content-Type': 'application/json',
            Accept: 'application/json',
            'X-Requested-With': 'XMLHttpRequest',
            'X-XSRF-TOKEN': xsrfToken(),
        },
        credentials: 'same-origin',
        body: JSON.stringify({ value }),
    });
    const body = await response.json().catch(() => ({}));
    if (response.ok) return { value: body.value };
    const errors = body.errors as Record<string, string | string[]> | undefined;
    const first = errors?.[name];
    return { error: (Array.isArray(first) ? first[0] : first) ?? body.message ?? '' };
}

/** A toggle, select, or input in a table cell that saves the row's value in place. */
export function EditableCell({ column, value: initial, url, label }: Props) {
    const t = useT();
    const [value, setValue] = useState<unknown>(initial);
    const [draft, setDraft] = useState(initial === null || initial === undefined ? '' : String(initial));
    const [status, setStatus] = useState<Status>({ state: 'idle' });

    useEffect(() => {
        setValue(initial);
        setDraft(initial === null || initial === undefined ? '' : String(initial));
    }, [initial]);

    useEffect(() => {
        if (status.state !== 'saved') return;
        const timer = setTimeout(() => setStatus({ state: 'idle' }), 1500);
        return () => clearTimeout(timer);
    }, [status]);

    async function submit(next: unknown) {
        const previous = value;
        setValue(next);
        setStatus({ state: 'saving' });
        const result = await save(url, column.name, next).catch(() => ({ error: '' }));
        if ('error' in result) {
            setValue(previous);
            setDraft(previous === null || previous === undefined ? '' : String(previous));
            setStatus({ state: 'error', message: result.error || t('Something went wrong.') });
            return;
        }
        setValue(result.value);
        setDraft(result.value === null || result.value === undefined ? '' : String(result.value));
        setStatus({ state: 'saved' });
        // Summaries under the table may count this row.
        router.reload({ only: ['summaries'] });
    }

    const error = status.state === 'error' ? status.message : undefined;
    const ring = error ? 'ring-rose-500' : 'ring-gray-950/10';
    const { format } = column;
    let control = null;

    if (format.type === 'toggle') {
        const on = Boolean(value);
        control = (
            <button
                type="button"
                role="switch"
                aria-checked={on}
                aria-label={label}
                disabled={status.state === 'saving'}
                onClick={() => submit(!on)}
                className={`relative inline-flex h-6 w-11 shrink-0 cursor-pointer rounded-full border-2 border-transparent transition-colors disabled:opacity-60 ${on ? 'bg-(--polypanel-primary-600)' : 'bg-gray-200'}`}
            >
                <span className={`inline-block size-5 rounded-full bg-white shadow ring-0 transition ${on ? 'translate-x-5 rtl:-translate-x-5' : 'translate-x-0'}`} />
            </button>
        );
    } else if (format.type === 'checkbox') {
        control = (
            <input
                type="checkbox"
                aria-label={label}
                checked={Boolean(value)}
                disabled={status.state === 'saving'}
                onChange={(event) => submit(event.target.checked)}
                className="size-4 cursor-pointer rounded border-gray-300 accent-(--polypanel-primary-600) focus:ring-(--polypanel-primary-600) disabled:opacity-60"
            />
        );
    } else if (format.type === 'select') {
        control = (
            <select
                aria-label={label}
                value={value === null || value === undefined ? '' : String(value)}
                disabled={status.state === 'saving'}
                onChange={(event) => submit(event.target.value === '' ? null : event.target.value)}
                className={`block w-full min-w-32 rounded-lg border-0 bg-surface py-1.5 ps-2.5 pe-8 text-sm text-gray-950 shadow-sm ring-1 ring-inset ${ring} focus:ring-2 focus:ring-(--polypanel-primary-600)`}
            >
                <option value="">—</option>
                {format.options.map((option) => (
                    <option key={option.value} value={option.value}>
                        {option.label}
                    </option>
                ))}
            </select>
        );
    } else if (format.type === 'text_input') {
        const commit = () => {
            const current = value === null || value === undefined ? '' : String(value);
            if (draft !== current) submit(draft);
        };
        control = (
            <input
                type={format.input_type}
                aria-label={label}
                value={draft}
                onChange={(event) => setDraft(event.target.value)}
                onBlur={commit}
                onKeyDown={(event) => {
                    if (event.key === 'Enter') {
                        event.preventDefault();
                        commit();
                    } else if (event.key === 'Escape') {
                        setDraft(value === null || value === undefined ? '' : String(value));
                        setStatus({ state: 'idle' });
                    }
                }}
                disabled={status.state === 'saving'}
                className={`block w-full min-w-24 rounded-lg border-0 bg-surface px-2.5 py-1.5 text-sm text-gray-950 shadow-sm ring-1 ring-inset ${ring} focus:ring-2 focus:ring-(--polypanel-primary-600) disabled:opacity-60`}
            />
        );
    }

    return (
        <div className="flex flex-col gap-1">
            <div className="flex items-center gap-2">
                {control}
                {status.state === 'saved' && (
                    <span role="status" className="text-xs font-medium text-emerald-600">
                        {t('Saved')}
                    </span>
                )}
            </div>
            {error && (
                <p role="alert" className="max-w-56 text-xs whitespace-normal text-rose-600">
                    {error}
                </p>
            )}
        </div>
    );
}

/** Whether a column is edited in the table. */
export function isEditable(column: Column): boolean {
    return column.format.type === 'toggle' || column.format.type === 'checkbox' || column.format.type === 'select' || column.format.type === 'text_input';
}
