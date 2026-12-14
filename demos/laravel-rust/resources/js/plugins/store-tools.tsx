import { type CustomColumnProps, type CustomEntryProps, type CustomFieldProps, type CustomWidgetProps, definePlugin, fetchJson, type HookComponentProps, useT } from '@polypanel/react';
import { useEffect, useState } from 'react';

/** The browser half of the demo's `StoreToolsPlugin`: the components its Rust half names. */
export default definePlugin({
    id: 'store-tools',
    fields: { 'star-rating': StarRatingField },
    columns: { 'star-rating': StarRatingColumn },
    entries: { 'star-rating': StarRatingEntry },
    components: { 'store-status': StoreStatus, announcement: Announcement },
    widgets: { 'publishing-goal': PublishingGoal },
});

function maxOf(props: Record<string, unknown>): number {
    return typeof props.max === 'number' ? props.max : 5;
}

function Star({ filled, className = 'size-5' }: { filled: boolean; className?: string }) {
    return (
        <svg viewBox="0 0 20 20" aria-hidden="true" className={`${className} ${filled ? 'fill-amber-400' : 'fill-gray-200'}`}>
            <path d="M10 1.5l2.6 5.3 5.9.9-4.25 4.1 1 5.85L10 14.9l-5.25 2.75 1-5.85L1.5 7.7l5.9-.9z" />
        </svg>
    );
}

/** Stars as read-only text for screen readers: "4 of 5 stars", or "Not rated". */
function Stars({ value, max }: { value: unknown; max: number }) {
    const t = useT();
    const count = Number(value) || 0;
    if (!count) return <span className="text-gray-400">{t('Not rated')}</span>;
    return (
        <span className="inline-flex items-center gap-0.5" role="img" aria-label={t(':count of :max stars', { count, max })}>
            {Array.from({ length: max }, (_, index) => (
                <Star key={index} filled={index < count} className="size-4" />
            ))}
        </span>
    );
}

/** A row of radio buttons drawn as stars; clicking the chosen star again clears it. */
function StarRatingField({ value, onChange, props, id, labelId, describedBy, disabled }: CustomFieldProps) {
    const t = useT();
    const max = maxOf(props);
    const current = Number(value) || 0;
    const [hovered, setHovered] = useState(0);
    const shown = hovered || current;

    return (
        <div role="radiogroup" aria-labelledby={labelId} aria-describedby={describedBy} className="flex items-center gap-1" onMouseLeave={() => setHovered(0)}>
            {Array.from({ length: max }, (_, index) => {
                const stars = index + 1;
                return (
                    <button
                        key={stars}
                        id={index === 0 ? id : undefined}
                        type="button"
                        role="radio"
                        aria-checked={current === stars}
                        aria-label={t(':count of :max stars', { count: stars, max })}
                        disabled={disabled}
                        onMouseEnter={() => setHovered(stars)}
                        onClick={() => onChange(current === stars ? null : stars)}
                        className="rounded p-0.5 focus-visible:outline-2 focus-visible:outline-(--polypanel-primary-600)"
                    >
                        <Star filled={stars <= shown} className="size-6" />
                    </button>
                );
            })}
        </div>
    );
}

function StarRatingColumn({ value, props }: CustomColumnProps) {
    return <Stars value={value} max={maxOf(props)} />;
}

function StarRatingEntry({ value, props }: CustomEntryProps) {
    return <Stars value={value} max={maxOf(props)} />;
}

/** Whether the store is open, from the plugin's own route; clicking it opens or closes the store. */
function StoreStatus({ panel }: HookComponentProps) {
    const t = useT();
    const url = `${panel.dashboardUrl ?? ''}/store-tools/status`;
    const [open, setOpen] = useState<boolean | null>(null);
    const [busy, setBusy] = useState(false);

    useEffect(() => {
        fetchJson<{ open: boolean }>(url)
            .then((status) => setOpen(status.open))
            .catch(() => {});
    }, [url]);

    function toggle() {
        setBusy(true);
        fetchJson<{ open: boolean }>(url, { method: 'POST', body: { open: !open } })
            .then((status) => setOpen(status.open))
            .catch(() => {})
            .finally(() => setBusy(false));
    }

    if (open === null) return null;
    return (
        <button
            type="button"
            onClick={toggle}
            disabled={busy}
            title={open ? t('Close the store') : t('Open the store')}
            className={`hidden items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-medium ring-1 sm:inline-flex ${open ? 'bg-emerald-50 text-emerald-700 ring-emerald-600/20' : 'bg-gray-50 text-gray-600 ring-gray-500/20'}`}
        >
            <span className={`size-1.5 rounded-full ${open ? 'bg-emerald-500' : 'bg-gray-400'}`} />
            {open ? t('Store open') : t('Store closed')}
        </button>
    );
}

function Announcement({ props }: HookComponentProps) {
    const t = useT();
    const [open, setOpen] = useState(true);
    if (!open || typeof props.message !== 'string') return null;
    return (
        <div className="flex items-center gap-3 rounded-xl bg-(--polypanel-primary-50) px-4 py-3 text-sm text-(--polypanel-primary-700) ring-1 ring-(--polypanel-primary-600)/20">
            <p className="flex-1">{t(props.message)}</p>
            <button type="button" onClick={() => setOpen(false)} className="font-medium hover:underline">
                {t('Dismiss')}
            </button>
        </div>
    );
}

/** Published products against the goal the plugin was given, as a progress bar. */
function PublishingGoal({ props }: CustomWidgetProps) {
    const t = useT();
    const goal = Math.max(1, Number(props.goal) || 1);
    const published = Number(props.published) || 0;
    const percent = Math.min(100, Math.round((published / goal) * 100));
    return (
        <div>
            <div className="flex items-baseline justify-between gap-3">
                <p className="text-3xl font-semibold tracking-tight text-gray-950">{percent}%</p>
                {published >= goal && <span className="rounded-full bg-emerald-100 px-2 py-0.5 text-xs font-medium text-emerald-700">{t('Goal reached')}</span>}
            </div>
            <div className="mt-4 h-2.5 overflow-hidden rounded-full bg-gray-100" role="progressbar" aria-valuemin={0} aria-valuemax={goal} aria-valuenow={published}>
                <div className="h-full rounded-full bg-emerald-500 transition-[width]" style={{ width: `${percent}%` }} />
            </div>
            <p className="mt-2 text-sm text-gray-500">{t(':count of :goal products published', { count: published, goal })}</p>
        </div>
    );
}
