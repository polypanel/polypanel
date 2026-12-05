import { createContext, type DragEvent, useContext, useRef, useState } from 'react';

import type { Field } from '../types';
import { useT } from './i18n';
import { Icon } from './Icon';

/** Where a form's upload fields send files, and the URLs of the files the record already holds. */
export type UploadTarget = {
    /** The resource's (or relation manager's) `upload` URL. */
    url: string;
    /** The key of the record being edited, if any. */
    record?: unknown;
    /** The URL of each file the record holds, by path: the record's `_files`. */
    files?: Record<string, string>;
};

export const UploadContext = createContext<UploadTarget | null>(null);

export function xsrfToken(): string {
    const match = document.cookie.match(/(?:^|; )XSRF-TOKEN=([^;]*)/);
    return match ? decodeURIComponent(match[1]) : '';
}

/** Split a record's `_files` from its values, so the form doesn't send it back. */
export function withoutFiles<T extends Record<string, unknown>>(record: T): [T, Record<string, string>] {
    const { _files, ...values } = record;
    return [values as T, (_files as Record<string, string> | undefined) ?? {}];
}

type Uploaded = { path: string; url: string | null; name: string; size: number };
type Pending = { id: number; name: string; progress: number };

type Props = {
    id: string;
    field: Field;
    value: unknown;
    describedBy?: string;
    invalid: boolean;
    onChange: (value: string | string[] | null) => void;
};

let uploads = 0;

/** A drop zone that uploads each file as soon as it's chosen, with previews of the field's files. */
export function FileUpload({ id, field, value, describedBy, invalid, onChange }: Props) {
    const t = useT();
    const target = useContext(UploadContext);
    const spec = field.upload ?? { multiple: false, image: false };
    const paths = spec.multiple ? (Array.isArray(value) ? value.map(String) : []) : typeof value === 'string' && value !== '' ? [value] : [];
    const latest = useRef(paths);
    latest.current = paths;
    const [known, setKnown] = useState<Record<string, Uploaded>>({});
    const [pending, setPending] = useState<Pending[]>([]);
    const [failure, setFailure] = useState<string | null>(null);
    const [dragging, setDragging] = useState(false);
    const input = useRef<HTMLInputElement>(null);

    const room = spec.multiple ? (field.maxItems ?? Infinity) - paths.length - pending.length : paths.length + pending.length === 0 ? 1 : 0;
    const open = !field.disabled && room > 0 && target !== null;

    function set(next: string[]) {
        latest.current = next;
        onChange(spec.multiple ? next : (next[0] ?? null));
    }

    function send(file: File) {
        if (!target) return;
        const upload = ++uploads;
        setPending((list) => [...list, { id: upload, name: file.name, progress: 0 }]);
        const data = new FormData();
        data.append('field', field.name);
        data.append('file', file);
        if (target.record !== undefined && target.record !== null) data.append('record', String(target.record));

        const request = new XMLHttpRequest();
        request.open('POST', target.url);
        request.setRequestHeader('Accept', 'application/json');
        request.setRequestHeader('X-Requested-With', 'XMLHttpRequest');
        request.setRequestHeader('X-XSRF-TOKEN', xsrfToken());
        request.upload.onprogress = (event) => {
            if (event.lengthComputable) setPending((list) => list.map((item) => (item.id === upload ? { ...item, progress: event.loaded / event.total } : item)));
        };
        request.onload = () => {
            setPending((list) => list.filter((item) => item.id !== upload));
            let body: (Uploaded & { message?: string; errors?: Record<string, string | string[]> }) | null = null;
            try {
                body = JSON.parse(request.responseText);
            } catch {
                body = null;
            }
            if (request.status >= 200 && request.status < 300 && body?.path) {
                const uploaded = body;
                setKnown((map) => ({ ...map, [uploaded.path]: uploaded }));
                set(spec.multiple ? [...latest.current, uploaded.path] : [uploaded.path]);
                return;
            }
            const error = body?.errors?.file;
            setFailure((Array.isArray(error) ? error[0] : error) ?? body?.message ?? t(':name could not be uploaded.', { name: file.name }));
        };
        request.onerror = () => {
            setPending((list) => list.filter((item) => item.id !== upload));
            setFailure(t(':name could not be uploaded.', { name: file.name }));
        };
        request.send(data);
    }

    function choose(files: FileList | null) {
        if (!files) return;
        setFailure(null);
        Array.from(files).slice(0, Math.max(room, 0)).forEach(send);
        if (input.current) input.current.value = '';
    }

    function drop(event: DragEvent) {
        event.preventDefault();
        setDragging(false);
        if (open) choose(event.dataTransfer.files);
    }

    const name = (path: string) => known[path]?.name ?? path.split('/').pop() ?? path;
    const url = (path: string) => known[path]?.url ?? target?.files?.[path] ?? null;

    return (
        <div className="space-y-3">
            {paths.length > 0 && (
                <ul className={spec.image ? 'flex flex-wrap gap-3' : 'divide-y divide-gray-200 rounded-lg ring-1 ring-gray-200'}>
                    {paths.map((path) => {
                        const href = url(path);
                        const remove = !field.disabled && (
                            <button
                                type="button"
                                onClick={() => set(latest.current.filter((item) => item !== path))}
                                className={spec.image ? 'absolute end-1 top-1 rounded-full bg-black/60 p-1 text-white hover:bg-black/80' : 'rounded p-1 text-gray-400 hover:bg-gray-100 hover:text-gray-600'}
                            >
                                <span className="sr-only">{t('Remove :name', { name: name(path) })}</span>
                                <Icon name="x-mark" className="size-4" />
                            </button>
                        );
                        return spec.image ? (
                            <li key={path} className="relative size-28 overflow-hidden rounded-lg bg-gray-100 ring-1 ring-gray-200">
                                {href ? <img src={href} alt={name(path)} className="size-full object-cover" /> : <span className="flex size-full items-center justify-center p-2 text-center text-xs break-all text-gray-500">{name(path)}</span>}
                                {remove}
                            </li>
                        ) : (
                            <li key={path} className="flex items-center gap-3 px-3 py-2 text-sm">
                                <Icon name="document-text" className="size-5 shrink-0 text-gray-400" />
                                {href ? (
                                    <a href={href} target="_blank" rel="noreferrer" className="min-w-0 flex-1 truncate text-(--tram-primary-600) hover:underline">
                                        {name(path)}
                                    </a>
                                ) : (
                                    <span className="min-w-0 flex-1 truncate text-gray-950">{name(path)}</span>
                                )}
                                {remove}
                            </li>
                        );
                    })}
                </ul>
            )}

            {pending.map((item) => (
                <div key={item.id} className="rounded-lg px-3 py-2 text-sm ring-1 ring-gray-200" role="status">
                    <div className="flex justify-between gap-3 text-gray-700">
                        <span className="truncate">{t('Uploading :name…', { name: item.name })}</span>
                        <span>{Math.round(item.progress * 100)}%</span>
                    </div>
                    <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-gray-100">
                        <div className="h-full rounded-full bg-(--tram-primary-600) transition-[width]" style={{ width: `${item.progress * 100}%` }} />
                    </div>
                </div>
            ))}

            {open && (
                <label
                    htmlFor={id}
                    onDragOver={(event) => {
                        event.preventDefault();
                        setDragging(true);
                    }}
                    onDragLeave={() => setDragging(false)}
                    onDrop={drop}
                    className={`flex cursor-pointer flex-col items-center justify-center gap-2 rounded-lg border-2 border-dashed px-4 py-6 text-center text-sm transition-colors focus-within:ring-2 focus-within:ring-(--tram-primary-600) ${
                        dragging ? 'border-(--tram-primary-600) bg-(--tram-primary-50)' : invalid ? 'border-rose-400' : 'border-gray-300 hover:border-gray-400'
                    }`}
                >
                    <Icon name="arrow-up-tray" className="size-6 text-gray-400" />
                    <span className="text-gray-700">
                        <span className="font-medium text-(--tram-primary-600)">{t('Choose a file')}</span> {t('or drag it here')}
                    </span>
                    {(spec.accept?.length || spec.maxSize) && (
                        <span className="text-xs text-gray-500">
                            {[spec.accept?.join(', '), spec.maxSize ? t('Up to :size KB', { size: spec.maxSize }) : null].filter(Boolean).join(' · ')}
                        </span>
                    )}
                    <input
                        ref={input}
                        id={id}
                        type="file"
                        className="sr-only"
                        accept={spec.accept?.join(',')}
                        multiple={spec.multiple}
                        aria-describedby={describedBy}
                        aria-invalid={invalid}
                        onChange={(event) => choose(event.target.files)}
                    />
                </label>
            )}

            {failure && (
                <p className="text-sm text-rose-600" role="alert">
                    {failure}
                </p>
            )}
        </div>
    );
}
