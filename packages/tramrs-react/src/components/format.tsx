import type { Column, RecordData } from '../types';
import type { Translate } from './i18n';
import { registry } from '../registry';
import { Icon } from './Icon';
import { badgeClasses, isColor } from './theme';

function truncate(text: string, limit?: number): string {
    return limit && text.length > limit ? `${text.slice(0, limit)}…` : text;
}

/** The paths a file value holds: one path, a list, or that list as JSON text. */
export function filePaths(value: unknown): string[] {
    if (Array.isArray(value)) return value.filter((item): item is string => typeof item === 'string' && item !== '');
    if (typeof value !== 'string' || value === '') return [];
    if (value.trimStart().startsWith('[')) {
        try {
            return filePaths(JSON.parse(value));
        } catch {
            return [];
        }
    }
    return [value];
}

/** The URL of each file a record holds, by path: its `_files`. */
export function fileUrls(record: RecordData | undefined): Record<string, string> {
    const files = record?._files;
    return files && typeof files === 'object' ? (files as Record<string, string>) : {};
}

/** The images at `paths`, overlapping when there are several. */
export function Images({ paths, files, size, circular }: { paths: string[]; files: Record<string, string>; size: number; circular: boolean }) {
    const shown = paths.filter((path) => files[path]);
    if (shown.length === 0) return <span className="text-gray-400">—</span>;
    return (
        <span className="flex -space-x-2 rtl:space-x-reverse">
            {shown.slice(0, 4).map((path) => (
                <img
                    key={path}
                    src={files[path]}
                    alt=""
                    loading="lazy"
                    style={{ height: size, width: size }}
                    className={`max-w-none shrink-0 object-cover ring-2 ring-surface ${circular ? 'rounded-full' : 'rounded-md'}`}
                />
            ))}
            {shown.length > 4 && (
                <span style={{ height: size, width: size }} className={`flex shrink-0 items-center justify-center bg-gray-100 text-xs font-medium text-gray-600 ring-2 ring-surface ${circular ? 'rounded-full' : 'rounded-md'}`}>
                    +{shown.length - 4}
                </span>
            )}
        </span>
    );
}

/** `record` supplies the URLs of an image column's files. */
export function CellValue({ column, value, record }: { column: Column; value: unknown; record?: RecordData }) {
    const { format } = column;

    if (format.type === 'image') {
        return <Images paths={filePaths(value)} files={fileUrls(record)} size={format.size} circular={format.circular} />;
    }

    if (format.type === 'custom') {
        const Custom = registry.column(format.component);
        if (Custom) return <Custom column={column} value={value} props={column.props ?? {}} />;
    }

    if (format.type === 'boolean' || format.type === 'toggle') {
        return value ? (
            <Icon name="check-circle" className="size-6 text-emerald-500" />
        ) : (
            <Icon name="x-circle" className="size-6 text-rose-500" />
        );
    }

    if (value === null || value === undefined || value === '') {
        return <span className="text-gray-400">—</span>;
    }

    switch (format.type) {
        case 'select':
            return <>{format.options.find((option) => option.value === String(value))?.label ?? String(value)}</>;
        case 'badge': {
            const color = format.colors.find(([match]) => match === String(value))?.[1] ?? 'primary';
            return (
                <span className={`inline-flex items-center rounded-md px-2 py-1 text-xs font-medium ring-1 ring-inset ${badgeClasses[isColor(color) ? color : 'gray']}`}>
                    {String(value)}
                </span>
            );
        }
        case 'money':
            return <>{new Intl.NumberFormat(undefined, { style: 'currency', currency: format.currency }).format(Number(value))}</>;
        case 'number':
            return <>{new Intl.NumberFormat(undefined, { maximumFractionDigits: format.decimals, minimumFractionDigits: format.decimals }).format(Number(value))}</>;
        case 'date':
            return <>{formatDate(String(value), { dateStyle: 'medium' })}</>;
        case 'date_time':
            return <>{formatDate(String(value), { dateStyle: 'medium', timeStyle: 'short' })}</>;
        default:
            return <>{truncate(String(value), column.limit)}</>;
    }
}

function formatDate(value: string, options: Intl.DateTimeFormatOptions): string {
    const date = new Date(value.includes('T') || value.length <= 10 ? value : value.replace(' ', 'T'));
    return Number.isNaN(date.getTime()) ? value : new Intl.DateTimeFormat(undefined, options).format(date);
}

/** Read `category.name` from `{ category: { name } }`. */
export function get(record: RecordData, path: string): unknown {
    return path.split('.').reduce<unknown>((value, key) => (value && typeof value === 'object' ? (value as RecordData)[key] : undefined), record);
}

/** A pagination link's label: page numbers as they are, "Previous" and "Next" translated. */
export function pageLabel(label: string, t: Translate): string {
    const text = label.replace('&laquo;', '').replace('&raquo;', '').trim();
    if (/^\d+$/.test(text) || text === '...') return text;
    return label.includes('&laquo;') ? `‹ ${t(text)}` : `${t(text)} ›`;
}
