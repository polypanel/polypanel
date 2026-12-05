import type { Column, RecordData } from '../types';
import type { Translate } from './i18n';
import { registry } from '../registry';
import { Icon } from './Icon';
import { badgeClasses, isColor } from './theme';

function truncate(text: string, limit?: number): string {
    return limit && text.length > limit ? `${text.slice(0, limit)}…` : text;
}

export function CellValue({ column, value }: { column: Column; value: unknown }) {
    const { format } = column;

    if (format.type === 'custom') {
        const Custom = registry.column(format.component);
        if (Custom) return <Custom column={column} value={value} props={column.props ?? {}} />;
    }

    if (format.type === 'boolean') {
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
