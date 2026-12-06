import { router } from '@inertiajs/react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';

import type { DatabaseNotification, NotificationsConfig } from '../types';
import { xsrfToken } from './endpoint';
import { useLanguage, useT } from './i18n';
import { Icon } from './Icon';
import { useModal } from './Modal';

const tone: Record<string, string> = {
    primary: 'bg-(--tram-primary-50) text-(--tram-primary-600)',
    success: 'bg-emerald-100 text-emerald-600',
    warning: 'bg-amber-100 text-amber-600',
    danger: 'bg-rose-100 text-rose-600',
    info: 'bg-sky-100 text-sky-600',
    gray: 'bg-gray-100 text-gray-600',
};

const linkTone: Record<string, string> = {
    primary: 'text-(--tram-primary-600) hover:text-(--tram-primary-700)',
    success: 'text-emerald-600 hover:text-emerald-700',
    warning: 'text-amber-600 hover:text-amber-700',
    danger: 'text-rose-600 hover:text-rose-700',
    info: 'text-sky-600 hover:text-sky-700',
    gray: 'text-gray-600 hover:text-gray-700',
};

type Listing = { notifications: DatabaseNotification[]; unread: number; hasMore: boolean; page: number; now: string };

async function call(url: string, method = 'GET'): Promise<Record<string, unknown> | null> {
    try {
        const response = await fetch(url, {
            method,
            credentials: 'same-origin',
            headers: { Accept: 'application/json', 'X-XSRF-TOKEN': xsrfToken() },
        });
        return response.ok ? await response.json() : null;
    } catch {
        return null;
    }
}

/** A database timestamp, read the same way on both sides so the difference holds across time zones. */
function instant(value: string): number {
    return Date.parse(value.includes('T') ? value : value.replace(' ', 'T'));
}

/** "5 minutes ago", in the panel's language. */
function ago(createdAt: string, now: string, locale: string): string {
    const seconds = Math.max(0, Math.round((instant(now) - instant(createdAt)) / 1000));
    const format = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' });
    if (Number.isNaN(seconds)) return createdAt;
    if (seconds < 60) return format.format(0, 'second');
    const units: [Intl.RelativeTimeFormatUnit, number][] = [
        ['year', 31536000],
        ['month', 2592000],
        ['week', 604800],
        ['day', 86400],
        ['hour', 3600],
        ['minute', 60],
    ];
    const [unit, size] = units.find(([, length]) => seconds >= length)!;
    return format.format(-Math.floor(seconds / size), unit);
}

/** The bell in the top bar: the unread count, and the user's notifications in a slide-over. */
export function NotificationBell({ config }: { config: NotificationsConfig }) {
    const t = useT();
    const [unread, setUnread] = useState(config.unread);
    const [open, setOpen] = useState(false);
    // Each page brings the count as it is now.
    useEffect(() => setUnread(config.unread), [config.unread]);

    // Check for new notifications every few seconds, while the page is visible.
    useEffect(() => {
        if (!config.polling) return;
        const timer = setInterval(() => {
            if (document.visibilityState !== 'visible') return;
            call(`${config.url}/unread`).then((body) => {
                if (body && typeof body.unread === 'number') setUnread(body.unread);
            });
        }, config.polling * 1000);
        return () => clearInterval(timer);
    }, [config.url, config.polling]);

    const label = unread > 0 ? t('Notifications (:count unread)', { count: unread }) : t('Notifications');
    return (
        <>
            <button type="button" onClick={() => setOpen(true)} className="relative -m-1.5 rounded-lg p-1.5 text-gray-500 hover:bg-gray-100 hover:text-gray-700" aria-label={label} title={label}>
                <Icon name="bell" className="size-6" />
                {unread > 0 && (
                    <span className="absolute -end-0.5 -top-0.5 grid h-4.5 min-w-4.5 place-items-center rounded-full bg-(--tram-primary-600) px-1 text-[0.65rem] font-semibold text-white" aria-hidden="true">
                        {unread > 99 ? '99+' : unread}
                    </span>
                )}
            </button>
            {open &&
                createPortal(
                    <NotificationsPanel url={config.url} polling={config.polling} onUnread={setUnread} onClose={() => setOpen(false)} />,
                    // Inside the panel's root, which holds its colors.
                    document.querySelector('.tram-root') ?? document.body,
                )}
        </>
    );
}

type PanelProps = {
    url: string;
    polling: number | null;
    onUnread: (count: number) => void;
    onClose: () => void;
};

function NotificationsPanel({ url, polling, onUnread, onClose }: PanelProps) {
    const t = useT();
    const { locale } = useLanguage();
    useModal(onClose);
    const [listing, setListing] = useState<Listing | null>(null);
    const [failed, setFailed] = useState(false);
    const pages = useRef(1);

    const load = useCallback(
        async (count: number) => {
            // Reload every page shown so far, so the list stays in step with the server.
            const loaded: DatabaseNotification[] = [];
            let last: Listing | null = null;
            for (let page = 1; page <= count; page++) {
                const body = (await call(`${url}?page=${page}`)) as Listing | null;
                if (!body) {
                    setFailed(true);
                    return;
                }
                loaded.push(...body.notifications);
                last = body;
                if (!body.hasMore) break;
            }
            if (!last) return;
            setFailed(false);
            setListing({ ...last, notifications: loaded });
            onUnread(last.unread);
        },
        [url, onUnread],
    );

    useEffect(() => {
        load(pages.current);
        if (!polling) return;
        const timer = setInterval(() => document.visibilityState === 'visible' && load(pages.current), polling * 1000);
        return () => clearInterval(timer);
    }, [load, polling]);

    async function change(path: string, method: string, update: (list: DatabaseNotification[]) => DatabaseNotification[]) {
        const body = await call(`${url}${path}`, method);
        if (!body) return;
        setListing((current) => (current ? { ...current, notifications: update(current.notifications), unread: Number(body.unread) } : current));
        onUnread(Number(body.unread));
    }

    const markRead = (item: DatabaseNotification) => change(`/${item.id}/read`, 'POST', (list) => list.map((other) => (other.id === item.id ? { ...other, read: true } : other)));
    const markUnread = (item: DatabaseNotification) => change(`/${item.id}/unread`, 'POST', (list) => list.map((other) => (other.id === item.id ? { ...other, read: false } : other)));
    const remove = (item: DatabaseNotification) => change(`/${item.id}`, 'DELETE', (list) => list.filter((other) => other.id !== item.id));
    const readAll = () => change('/read-all', 'POST', (list) => list.map((other) => ({ ...other, read: true })));
    const clear = () => change('', 'DELETE', () => []).then(() => setListing((current) => (current ? { ...current, hasMore: false } : current)));

    async function run(item: DatabaseNotification, action: DatabaseNotification['actions'][number]) {
        if (action.markAsRead && !item.read) await markRead(item);
        if (action.markAsUnread && item.read) await markUnread(item);
        if (!action.url) return;
        if (action.newTab) {
            window.open(action.url, '_blank', 'noopener');
        } else if (action.url.startsWith('/') && !action.url.startsWith('//')) {
            onClose();
            router.visit(action.url);
        } else {
            window.location.assign(action.url);
        }
    }

    const items = listing?.notifications ?? [];
    return (
        <div className="fixed inset-0 z-50" role="dialog" aria-modal="true" aria-labelledby="tram-notifications-heading">
            <div className="absolute inset-0 bg-black/40" onClick={onClose} />
            <div className="absolute inset-y-0 end-0 flex w-full max-w-md flex-col bg-surface shadow-xl">
                <div className="flex items-center justify-between gap-3 border-b border-gray-200 px-5 py-4">
                    <h2 id="tram-notifications-heading" className="flex items-center gap-2 text-base font-semibold text-gray-950">
                        {t('Notifications')}
                        {(listing?.unread ?? 0) > 0 && <span className="rounded-full bg-(--tram-primary-50) px-2 py-0.5 text-xs font-medium text-(--tram-primary-700)">{listing!.unread}</span>}
                    </h2>
                    <button type="button" onClick={onClose} className="rounded-lg p-1.5 text-gray-400 hover:bg-gray-100 hover:text-gray-600">
                        <span className="sr-only">{t('Close')}</span>
                        <Icon name="x-mark" className="size-5" />
                    </button>
                </div>
                {items.length > 0 && (
                    <div className="flex gap-4 border-b border-gray-200 px-5 py-2 text-sm">
                        <button type="button" onClick={readAll} disabled={!listing?.unread} className="font-medium text-(--tram-primary-600) hover:text-(--tram-primary-700) disabled:text-gray-400">
                            {t('Mark all as read')}
                        </button>
                        <button type="button" onClick={clear} className="font-medium text-rose-600 hover:text-rose-700">
                            {t('Clear')}
                        </button>
                    </div>
                )}
                <div className="flex-1 overflow-y-auto">
                    {listing === null ? (
                        <p className="px-5 py-10 text-center text-sm text-gray-500" role="status">
                            {failed ? t('Something went wrong.') : t('Loading…')}
                        </p>
                    ) : items.length === 0 ? (
                        <div className="px-5 py-16 text-center">
                            <div className="mx-auto grid size-12 place-items-center rounded-full bg-gray-100 text-gray-400">
                                <Icon name="bell" className="size-6" />
                            </div>
                            <p className="mt-4 text-sm font-medium text-gray-950">{t('No notifications')}</p>
                            <p className="mt-1 text-sm text-gray-500">{t('Please check again later.')}</p>
                        </div>
                    ) : (
                        <ul className="divide-y divide-gray-200">
                            {items.map((item) => (
                                <li key={item.id} className={`flex gap-3 px-5 py-4 ${item.read ? '' : 'bg-(--tram-primary-50)/40'}`}>
                                    <div className={`grid size-9 shrink-0 place-items-center rounded-full ${tone[item.color ?? 'gray'] ?? tone.gray}`}>
                                        <Icon name={item.icon ?? 'bell'} className="size-5" />
                                    </div>
                                    <div className="min-w-0 flex-1">
                                        <div className="flex items-start justify-between gap-2">
                                            <p className={`text-sm text-gray-950 ${item.read ? 'font-medium' : 'font-semibold'}`}>
                                                {!item.read && <span className="me-1.5 inline-block size-2 rounded-full bg-(--tram-primary-600) align-middle" aria-label={t('Unread')} />}
                                                {t(item.title, item.params)}
                                            </p>
                                            <div className="flex shrink-0 gap-0.5 text-gray-400">
                                                <button
                                                    type="button"
                                                    onClick={() => (item.read ? markUnread(item) : markRead(item))}
                                                    title={item.read ? t('Mark as unread') : t('Mark as read')}
                                                    className="rounded p-1 hover:bg-gray-100 hover:text-gray-600"
                                                >
                                                    <span className="sr-only">{item.read ? t('Mark as unread') : t('Mark as read')}</span>
                                                    <Icon name={item.read ? 'envelope' : 'check'} className="size-4" />
                                                </button>
                                                <button type="button" onClick={() => remove(item)} title={t('Delete')} className="rounded p-1 hover:bg-gray-100 hover:text-rose-600">
                                                    <span className="sr-only">{t('Delete')}</span>
                                                    <Icon name="trash" className="size-4" />
                                                </button>
                                            </div>
                                        </div>
                                        {item.body && <p className="mt-0.5 text-sm whitespace-pre-line text-gray-600">{t(item.body, item.params)}</p>}
                                        <p className="mt-1 text-xs text-gray-500">
                                            <time dateTime={item.createdAt}>{ago(item.createdAt, listing.now, locale)}</time>
                                        </p>
                                        {item.actions.length > 0 && (
                                            <div className="mt-2 flex flex-wrap gap-x-4 gap-y-2">
                                                {item.actions.map((action) => (
                                                    <button
                                                        key={action.name}
                                                        type="button"
                                                        onClick={() => run(item, action)}
                                                        className={
                                                            action.button
                                                                ? 'rounded-lg bg-(--tram-primary-600) px-2.5 py-1 text-xs font-semibold text-white shadow-sm hover:bg-(--tram-primary-500)'
                                                                : `text-sm font-medium ${linkTone[action.color ?? 'primary'] ?? linkTone.primary}`
                                                        }
                                                    >
                                                        {t(action.label ?? action.name.charAt(0).toUpperCase() + action.name.slice(1))}
                                                        {action.newTab && <Icon name="arrow-top-right-on-square" className="ms-1 inline size-3.5 align-[-2px]" />}
                                                    </button>
                                                ))}
                                            </div>
                                        )}
                                    </div>
                                </li>
                            ))}
                        </ul>
                    )}
                    {listing?.hasMore && (
                        <div className="px-5 py-4 text-center">
                            <button
                                type="button"
                                onClick={() => {
                                    pages.current += 1;
                                    load(pages.current);
                                }}
                                className="text-sm font-medium text-(--tram-primary-600) hover:text-(--tram-primary-700)"
                            >
                                {t('Load more')}
                            </button>
                        </div>
                    )}
                </div>
            </div>
        </div>
    );
}
