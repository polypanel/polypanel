import type { Column, RecordData } from '../types';
import type { Translate } from './i18n';
import { registry } from '../registry';
import { Icon } from './Icon';
import { badgeClasses, isColor } from './theme';
import { useLanguage } from './i18n';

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

    if (format.type === 'boolean' || format.type === 'toggle' || format.type === 'checkbox') {
        return value ? (
            <Icon name="check-circle" className="size-6 text-emerald-500" />
        ) : (
            <Icon name="x-circle" className="size-6 text-rose-500" />
        );
    }

    if (value === null || value === undefined || value === '') {
        return <span className="text-gray-400">—</span>;
    }

    if (column.since && (format.type === 'date' || format.type === 'date_time')) {
        return <Since value={String(value)} options={format.type === 'date' ? { dateStyle: 'medium' } : { dateStyle: 'medium', timeStyle: 'short' }} />;
    }

    switch (format.type) {
        case 'color':
            return (
                <span className="inline-flex items-center gap-2">
                    <span aria-hidden="true" className="size-5 shrink-0 rounded-md ring-1 ring-gray-950/10 ring-inset" style={{ backgroundColor: String(value) }} />
                    <span className="font-mono text-xs">{String(value)}</span>
                </span>
            );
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

/** A stored time as milliseconds: times without a zone are the server's UTC. */
export function instant(value: string): number {
    const iso = value.includes('T') ? value : value.length <= 10 ? `${value}T00:00:00` : value.replace(' ', 'T');
    return Date.parse(/(Z|[+-]\d\d:?\d\d)$/.test(iso) ? iso : `${iso}Z`);
}

/** "5 minutes ago" or "in 2 days", in `locale`, for the time between `from` and `now` (milliseconds). */
export function relativeTime(from: number, now: number, locale: string): string {
    const seconds = Math.round((from - now) / 1000);
    const format = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' });
    const size = Math.abs(seconds);
    if (size < 60) return format.format(0, 'second');
    const units: [Intl.RelativeTimeFormatUnit, number][] = [
        ['year', 31536000],
        ['month', 2592000],
        ['week', 604800],
        ['day', 86400],
        ['hour', 3600],
        ['minute', 60],
    ];
    const [unit, length] = units.find(([, length]) => size >= length)!;
    return format.format(Math.sign(seconds) * Math.floor(size / length), unit);
}

/** A time as the time since (or until) it, in the panel's language, with the full date as its title. */
function Since({ value, options }: { value: string; options: Intl.DateTimeFormatOptions }) {
    const { locale } = useLanguage();
    const at = instant(value);
    if (Number.isNaN(at)) return <>{value}</>;
    return (
        <time dateTime={new Date(at).toISOString()} title={new Intl.DateTimeFormat(locale, options).format(at)}>
            {relativeTime(at, Date.now(), locale)}
        </time>
    );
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

/** The text and flex classes that put a column's heading and cells where it's aligned. */
export function alignment(column: Column): { text: string; flex: string } {
    switch (column.alignment) {
        case 'center':
            return { text: 'text-center', flex: 'flex justify-center' };
        case 'end':
            return { text: 'text-end', flex: 'flex justify-end' };
        default:
            return { text: 'text-start', flex: '' };
    }
}

/** A cell's tooltip: the column's, with `:value` filled in. */
export function cellTooltip(column: Column, value: unknown, t: Translate): string | undefined {
    if (!column.tooltip) return undefined;
    return t(column.tooltip, { value: value === null || value === undefined ? '' : String(value) });
}

/** Runs of neighbouring columns under one group heading, or under none. */
export function columnGroups(columns: Column[]): { label: string | null; span: number }[] {
    const runs: { label: string | null; span: number }[] = [];
    for (const column of columns) {
        const label = column.group ?? null;
        const last = runs[runs.length - 1];
        if (last && last.label === label) last.span += 1;
        else runs.push({ label, span: 1 });
    }
    return runs;
}
