import { useState } from 'react';

import { registry } from '../registry';
import type { Column, Field, RecordData } from '../types';
import { Markdown } from './fields';
import { CellValue, filePaths, fileUrls, get, Images } from './format';
import { useT } from './i18n';
import { Icon } from './Icon';
import { RichText } from './richEditor';

function isEmpty(value: unknown): boolean {
    return value === null || value === undefined || value === '' || (Array.isArray(value) && value.length === 0) || (typeof value === 'object' && !Array.isArray(value) && Object.keys(value as object).length === 0);
}

/** The label an option list gives a stored value, or the value itself. */
function optionLabel(field: Field, value: unknown): string {
    return field.options?.find((option) => option.value === String(value))?.label ?? String(value);
}

/** A code entry's text: JSON, stored or decoded, indented; anything else as it is. */
function codeText(value: unknown, language?: string): string {
    if (typeof value !== 'string') return JSON.stringify(value, null, 2);
    if (language === 'json') {
        try {
            return JSON.stringify(JSON.parse(value), null, 2);
        } catch {
            return value;
        }
    }
    return value;
}

/** One infolist entry: its label, then its formatted value. */
export function Entry({ field, record }: { field: Field; record: RecordData }) {
    const t = useT();
    const value = get(record, field.name);
    return (
        <div>
            <dt className="text-sm font-medium text-gray-500">{t(field.label ?? '')}</dt>
            <dd className="mt-1.5 text-sm text-gray-950">
                <EntryValue field={field} value={value} record={record} />
            </dd>
            {field.helperText && <p className="mt-1 text-xs text-gray-500">{t(field.helperText)}</p>}
        </div>
    );
}

function EntryValue({ field, value, record }: { field: Field; value: unknown; record: RecordData }) {
    const t = useT();
    const spec = field.entry ?? { format: { type: 'text' as const }, copyable: false };
    const format = spec.format;

    if (format.type === 'custom') {
        const Custom = registry.entry(format.component);
        if (Custom) return <Custom field={field} value={value} record={record} props={spec.props ?? {}} />;
    }

    if (format.type !== 'boolean' && isEmpty(value)) {
        return <span className="text-gray-400">{spec.placeholder ? t(spec.placeholder) : '—'}</span>;
    }

    switch (format.type) {
        case 'color': {
            const color = String(value);
            return (
                <span className="inline-flex items-center gap-2">
                    <span className="size-5 rounded-md ring-1 ring-gray-950/10" style={{ backgroundColor: color }} />
                    <span className="font-mono">{color}</span>
                    {spec.copyable && <CopyButton text={color} />}
                </span>
            );
        }
        case 'code': {
            const code = codeText(value, format.language);
            return (
                <div className="relative">
                    <pre className="max-h-96 overflow-auto rounded-lg bg-gray-950 p-4 font-mono text-xs leading-relaxed text-gray-100" dir="ltr" aria-label={format.language ? t(':language code', { language: format.language.toUpperCase() }) : undefined}>
                        <code>{code}</code>
                    </pre>
                    <div className="absolute end-2 top-2 rounded-md bg-gray-800 px-1 text-gray-100">
                        <CopyButton text={code} />
                    </div>
                </div>
            );
        }
        case 'markdown':
            return <Markdown source={String(value)} />;
        case 'html':
            return <RichText html={String(value)} />;
        case 'blocks': {
            const items = Array.isArray(value) ? (value as { type: string; data?: RecordData }[]) : [];
            return (
                <div className="space-y-3">
                    {items.map((item, index) => {
                        const block = field.blocks?.find((candidate) => candidate.name === item.type);
                        if (!block) return null;
                        return (
                            <div key={index} className="rounded-lg ring-1 ring-gray-200">
                                <p className="flex items-center gap-2 border-b border-gray-200 bg-gray-50 px-4 py-2 text-xs font-medium text-gray-500">
                                    {block.icon && <Icon name={block.icon} className="size-4" />}
                                    {t(block.label)}
                                </p>
                                <dl className={`grid grid-cols-1 gap-4 p-4 ${block.columns >= 2 ? 'sm:grid-cols-2' : ''}`}>
                                    {block.schema.map((child) => (
                                        <Entry key={child.name} field={child} record={item.data ?? {}} />
                                    ))}
                                </dl>
                            </div>
                        );
                    })}
                </div>
            );
        }
        case 'image':
            return <Images paths={filePaths(value)} files={fileUrls(record)} size={format.size} circular={format.circular} />;
        case 'files': {
            const files = fileUrls(record);
            return (
                <ul className="space-y-1">
                    {filePaths(value).map((path) => (
                        <li key={path} className="flex items-center gap-2">
                            <Icon name="document-text" className="size-4 shrink-0 text-gray-400" />
                            {files[path] ? (
                                <a href={files[path]} target="_blank" rel="noreferrer" className="truncate text-(--polypanel-primary-600) hover:underline">
                                    {path.split('/').pop()}
                                </a>
                            ) : (
                                <span className="truncate">{path.split('/').pop()}</span>
                            )}
                        </li>
                    ))}
                </ul>
            );
        }
        case 'list': {
            const items = Array.isArray(value) ? value : [value];
            return (
                <div className="flex flex-wrap gap-1.5">
                    {items.map((item, index) => (
                        <span key={index} className="inline-flex items-center rounded-md bg-(--polypanel-primary-50) px-2 py-0.5 text-xs font-medium text-(--polypanel-primary-700) ring-1 ring-(--polypanel-primary-600)/20 ring-inset">
                            {optionLabel(field, item)}
                        </span>
                    ))}
                </div>
            );
        }
        case 'key_value':
            return (
                <dl className="divide-y divide-gray-200 overflow-hidden rounded-lg ring-1 ring-gray-200">
                    {Object.entries(value as Record<string, unknown>).map(([key, item]) => (
                        <div key={key} className="grid grid-cols-3 gap-4 px-3 py-2">
                            <dt className="font-medium text-gray-500">{key}</dt>
                            <dd className="col-span-2">{String(item ?? '')}</dd>
                        </div>
                    ))}
                </dl>
            );
        case 'repeatable': {
            const items = Array.isArray(value) ? (value as RecordData[]) : [];
            const children = field.schema ?? [];
            return (
                <div className="space-y-3">
                    {items.map((item, index) => (
                        <dl key={index} className="grid grid-cols-1 gap-4 rounded-lg p-4 ring-1 ring-gray-200 sm:grid-cols-3">
                            {children.map((child) => (
                                <Entry key={child.name} field={child} record={item} />
                            ))}
                        </dl>
                    ))}
                </div>
            );
        }
        default: {
            const shown = field.options?.length ? optionLabel(field, value) : value;
            const column: Column = { name: field.name, label: field.label, sortable: false, searchable: false, toggleable: false, format, limit: spec.limit };
            return (
                <span className="inline-flex items-center gap-1.5">
                    {field.prefix && <span className="text-gray-500">{field.prefix}</span>}
                    <CellValue column={column} value={shown} />
                    {field.suffix && <span className="text-gray-500">{field.suffix}</span>}
                    {spec.copyable && <CopyButton text={String(value)} />}
                </span>
            );
        }
    }
}

function CopyButton({ text }: { text: string }) {
    const t = useT();
    const [copied, setCopied] = useState(false);
    return (
        <button
            type="button"
            onClick={() => {
                void navigator.clipboard?.writeText(text);
                setCopied(true);
                setTimeout(() => setCopied(false), 1500);
            }}
            className="rounded p-0.5 text-gray-400 hover:text-gray-700"
            title={copied ? t('Copied') : t('Copy')}
        >
            <span className="sr-only">{copied ? t('Copied') : t('Copy')}</span>
            <Icon name={copied ? 'check-circle' : 'clipboard'} className="size-4" />
        </button>
    );
}
