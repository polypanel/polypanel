import { Head, Link, router, usePage } from '@inertiajs/react';
import { type ReactNode, useEffect, useState } from 'react';

import type { Breadcrumb, NavigationBadge, NavigationItem, Notification, PanelProps, SubNavigationItem } from '../types';
import { BrandHead, BrandMark, NavigationBadgePill } from './Brand';
import { GlobalSearch } from './GlobalSearch';
import { RenderHook } from './RenderHook';
import { useDocumentLanguage, useLanguage, useT } from './i18n';
import { Icon } from './Icon';
import { NotificationBell } from './notifications';
import { TenantMenu } from './TenantMenu';
import { ThemeHead } from './ThemeHead';
import { ThemeMenu } from './ThemeMenu';
import { primaryStyle, usePrimaryColor } from './theme';

type Props = {
    panel: PanelProps;
    title: string;
    breadcrumbs?: Breadcrumb[];
    /** Links between a record's pages, beside the content; else the cluster's, if any. */
    subNavigation?: SubNavigationItem[];
    actions?: ReactNode;
    children: ReactNode;
};

function groups(items: NavigationItem[]): [string | null, NavigationItem[]][] {
    const grouped = new Map<string | null, NavigationItem[]>();
    for (const item of items) {
        grouped.set(item.group, [...(grouped.get(item.group) ?? []), item]);
    }
    // The panel sends items in order: ungrouped first, then each group.
    return [...grouped.entries()];
}

type NavLinkProps = {
    href: string;
    icon: string;
    label: string;
    active: boolean;
    external?: boolean;
    newTab?: boolean;
    badge?: NavigationBadge | null;
    /** Only the icon, for a folded sidebar. */
    compact?: boolean;
};

function NavLink({ href, icon, label, active, external = false, newTab = false, badge, compact = false }: NavLinkProps) {
    const className = `flex items-center gap-x-3 rounded-lg px-2 py-2 text-sm font-medium ${compact ? 'justify-center' : ''} ${active ? 'bg-gray-100 text-(--polypanel-primary-600)' : 'text-gray-700 hover:bg-gray-50'}`;
    const content = (
        <>
            <span className="relative shrink-0">
                <Icon name={icon} className={`size-5 ${active ? 'text-(--polypanel-primary-600)' : 'text-gray-400'}`} />
                {compact && badge && <NavigationBadgePill badge={badge} dot />}
            </span>
            {compact ? (
                <span className="sr-only">{badge ? `${label} (${badge.text})` : label}</span>
            ) : (
                <>
                    <span className="flex-1">{label}</span>
                    {badge && <NavigationBadgePill badge={badge} />}
                    {newTab && <Icon name="arrow-top-right-on-square" className="size-4 text-gray-400" />}
                </>
            )}
        </>
    );
    const title = compact ? label : undefined;
    if (external) {
        return (
            <a href={href} title={title} aria-current={active ? 'page' : undefined} className={className} {...(newTab ? { target: '_blank', rel: 'noopener noreferrer' } : {})}>
                {content}
            </a>
        );
    }
    return (
        <Link href={href} title={title} aria-current={active ? 'page' : undefined} className={className}>
            {content}
        </Link>
    );
}

/** A navigation group in the top bar: a button that opens the group's links. */
function TopNavGroup({ label, items }: { label: string; items: NavigationItem[] }) {
    const t = useT();
    const [open, setOpen] = useState(false);
    const active = items.some((item) => item.active);
    const badges = items.filter((item) => item.badge).length;
    return (
        <div className="relative" onKeyDown={(event) => event.key === 'Escape' && setOpen(false)}>
            <button
                type="button"
                onClick={() => setOpen(!open)}
                aria-haspopup="menu"
                aria-expanded={open}
                className={`flex items-center gap-1 rounded-lg px-3 py-2 text-sm font-medium ${active ? 'bg-gray-100 text-(--polypanel-primary-600)' : 'text-gray-700 hover:bg-gray-50'}`}
            >
                {t(label)}
                {badges > 0 && <span aria-hidden className="size-1.5 rounded-full bg-(--polypanel-primary-600)" />}
                <Icon name="chevron-down" className="size-4 text-gray-400" />
            </button>
            {open && (
                <>
                    <div className="fixed inset-0 z-40" onClick={() => setOpen(false)} />
                    <div role="menu" className="absolute start-0 z-50 mt-2 w-64 space-y-1 rounded-lg bg-surface p-1 shadow-lg ring-1 ring-gray-950/10">
                        {items.map((item) => (
                            <NavLink key={item.url} href={item.url} icon={item.icon} label={t(item.label)} active={item.active} external={item.external} newTab={item.newTab} badge={item.badge} />
                        ))}
                    </div>
                </>
            )}
        </div>
    );
}

/** Whether the sidebar is folded, kept in the browser per panel. */
function useCollapsed(panel: PanelProps): [boolean, (collapsed: boolean) => void] {
    const key = `polypanel.sidebar.${panel.id}`;
    const allowed = panel.layout?.sidebarCollapsible === true && panel.layout?.topNavigation !== true;
    const [collapsed, setCollapsed] = useState(() => {
        if (!allowed || typeof window === 'undefined') return false;
        return window.localStorage.getItem(key) === 'collapsed';
    });
    return [
        allowed && collapsed,
        (value: boolean) => {
            setCollapsed(value);
            window.localStorage.setItem(key, value ? 'collapsed' : 'open');
        },
    ];
}

function Toast() {
    const t = useT();
    const flash = usePage().flash as Record<string, unknown>;
    const notification = flash.polypanel as Notification | undefined;
    const [visible, setVisible] = useState<Notification | null>(null);

    useEffect(() => {
        if (!notification) return;
        setVisible(notification);
        const timer = setTimeout(() => setVisible(null), 4000);
        return () => clearTimeout(timer);
    }, [notification]);

    if (!visible) return null;

    const [icon, color] =
        visible.type === 'success' ? ['check-circle', 'text-emerald-500'] : visible.type === 'warning' ? ['exclamation-triangle', 'text-amber-500'] : ['x-circle', 'text-rose-500'];
    return (
        <div className="pointer-events-none fixed inset-x-0 top-4 z-50 flex justify-center px-4 sm:justify-end">
            <div role="status" className="pointer-events-auto flex w-full max-w-sm items-center gap-3 rounded-xl bg-surface p-4 shadow-lg ring-1 ring-gray-950/5">
                <Icon name={icon} className={`size-6 ${color}`} />
                <p className="flex-1 text-sm font-medium text-gray-900">{visible.message}</p>
                <button type="button" onClick={() => setVisible(null)} className="text-gray-400 hover:text-gray-500">
                    <span className="sr-only">{t('Close')}</span>
                    <Icon name="x-mark" className="size-5" />
                </button>
            </div>
        </div>
    );
}

/** The language menu, shown when the panel offers more than one language. */
function LanguageMenu() {
    const t = useT();
    const { locale, locales, localeUrl } = useLanguage();
    const [open, setOpen] = useState(false);
    if (locales.length < 2) return null;

    return (
        <div className="relative">
            <button type="button" onClick={() => setOpen(!open)} aria-haspopup="menu" aria-expanded={open} className="flex items-center gap-1 rounded-lg p-2 text-sm font-medium text-gray-500 uppercase hover:bg-gray-100 hover:text-gray-700">
                <span className="sr-only">{t('Language')}</span>
                <Icon name="language" className="size-5" />
                {locale}
            </button>
            {open && (
                <>
                    <div className="fixed inset-0 z-40" onClick={() => setOpen(false)} />
                    <div role="menu" className="absolute end-0 z-50 mt-2 w-40 rounded-lg bg-surface p-1 shadow-lg ring-1 ring-gray-950/10">
                        {locales.map((option) => (
                            <button
                                key={option.code}
                                type="button"
                                role="menuitemradio"
                                aria-checked={option.code === locale}
                                lang={option.code}
                                onClick={() => {
                                    setOpen(false);
                                    router.post(localeUrl, { locale: option.code }, { preserveScroll: true });
                                }}
                                className={`flex w-full items-center rounded-md px-3 py-2 text-sm hover:bg-gray-50 ${option.code === locale ? 'font-medium text-(--polypanel-primary-600)' : 'text-gray-700'}`}
                            >
                                {option.label}
                            </button>
                        ))}
                    </div>
                </>
            )}
        </div>
    );
}

function UserMenu({ account }: { account: NonNullable<PanelProps['account']> }) {
    const t = useT();
    const [open, setOpen] = useState(false);
    const name = account.name ?? account.email ?? t('Account');
    return (
        <div className="relative">
            <button type="button" onClick={() => setOpen(!open)} aria-haspopup="menu" aria-expanded={open} className="flex items-center gap-2 rounded-full p-1 pe-2 text-sm font-medium text-gray-700 hover:bg-gray-100">
                <span className="grid size-8 place-items-center rounded-full bg-(--polypanel-primary-100) text-sm font-semibold text-(--polypanel-primary-700)">{name.charAt(0).toUpperCase()}</span>
                <span className="hidden sm:inline">{name}</span>
                <Icon name="chevron-down" className="size-4 text-gray-400" />
            </button>
            {open && (
                <>
                    <div className="fixed inset-0 z-40" onClick={() => setOpen(false)} />
                    <div role="menu" className="absolute end-0 z-50 mt-2 w-56 rounded-lg bg-surface p-1 shadow-lg ring-1 ring-gray-950/10">
                        <div className="border-b border-gray-100 px-3 py-2">
                            <p className="truncate text-sm font-medium text-gray-950">{name}</p>
                            {account.email && <p className="truncate text-xs text-gray-500">{account.email}</p>}
                        </div>
                        <Link href={account.profileUrl} role="menuitem" className="mt-1 flex items-center gap-2 rounded-md px-3 py-2 text-sm text-gray-700 hover:bg-gray-50">
                            <Icon name="user-circle" className="size-4 text-gray-400" />
                            {t('Profile')}
                        </Link>
                        {(account.items ?? []).map((item) => {
                            const className = 'flex items-center gap-2 rounded-md px-3 py-2 text-sm text-gray-700 hover:bg-gray-50';
                            const content = (
                                <>
                                    <Icon name={item.icon} className="size-4 text-gray-400" />
                                    <span className="flex-1">{t(item.label)}</span>
                                    {item.newTab && <Icon name="arrow-top-right-on-square" className="size-4 text-gray-400" />}
                                </>
                            );
                            return item.external ? (
                                <a key={item.url} href={item.url} role="menuitem" className={className} {...(item.newTab ? { target: '_blank', rel: 'noopener noreferrer' } : {})}>
                                    {content}
                                </a>
                            ) : (
                                <Link key={item.url} href={item.url} role="menuitem" className={className}>
                                    {content}
                                </Link>
                            );
                        })}
                        <Link href={account.logoutUrl} method="post" as="button" role="menuitem" className="flex w-full items-center gap-2 rounded-md px-3 py-2 text-sm text-gray-700 hover:bg-gray-50">
                            <Icon name="arrow-right-start-on-rectangle" className="size-4 text-gray-400" />
                            {t('Sign out')}
                        </Link>
                    </div>
                </>
            )}
        </div>
    );
}

/** A cluster's or a record's pages: a column beside the content on wide screens, a row above it on small ones. */
function SubNavigation({ label, items }: { label: string; items: SubNavigationItem[] }) {
    const t = useT();
    return (
        <nav aria-label={label} className="shrink-0 lg:sticky lg:top-24 lg:w-56">
            <ul className="flex gap-1 overflow-x-auto rounded-xl bg-surface p-1 shadow-sm ring-1 ring-gray-950/5 lg:flex-col">
                {items.map((item) => (
                    <li key={item.url}>
                        <Link
                            href={item.url}
                            aria-current={item.active ? 'page' : undefined}
                            className={`flex items-center gap-x-2 rounded-lg px-3 py-2 text-sm font-medium whitespace-nowrap ${item.active ? 'bg-gray-100 text-(--polypanel-primary-600)' : 'text-gray-600 hover:bg-gray-50 hover:text-gray-800'}`}
                        >
                            <Icon name={item.icon} className={`size-5 shrink-0 ${item.active ? 'text-(--polypanel-primary-600)' : 'text-gray-400'}`} />
                            {t(item.label)}
                        </Link>
                    </li>
                ))}
            </ul>
        </nav>
    );
}

export function Layout({ panel, title, breadcrumbs = [], subNavigation, actions, children }: Props) {
    const [open, setOpen] = useState(false);
    const t = useT();
    useDocumentLanguage();
    usePrimaryColor(panel.primaryColor, panel.theme);
    const [collapsed, setCollapsed] = useCollapsed(panel);
    const topNavigation = panel.layout?.topNavigation === true;
    const collapsible = panel.layout?.sidebarCollapsible === true && !topNavigation;
    const grouped = groups(panel.navigation);
    const sub = subNavigation?.length ? { label: t('Record navigation'), items: subNavigation } : panel.subNavigation?.items.length ? { label: t(panel.subNavigation.label), items: panel.subNavigation.items } : null;

    const sidebar = (compact: boolean) => (
        <nav className={`flex flex-1 flex-col ${compact ? 'gap-y-3' : 'gap-y-6'}`}>
            <RenderHook name="sidebar.nav.start" panel={panel} />
            <NavLink href={panel.dashboardUrl} icon="home" label={t('Dashboard')} active={panel.dashboardActive} compact={compact} />
            {grouped.map(([group, items]) => (
                <div key={group ?? '_'} className="space-y-1">
                    {group && (compact ? <hr className="mx-2 mb-3 border-gray-200" /> : <p className="px-2 pb-1 text-xs font-semibold tracking-wide text-gray-500 uppercase">{t(group)}</p>)}
                    {items.map((item) => (
                        <NavLink key={item.url} href={item.url} icon={item.icon} label={t(item.label)} active={item.active} external={item.external} newTab={item.newTab} badge={item.badge} compact={compact} />
                    ))}
                </div>
            ))}
            <RenderHook name="sidebar.nav.end" panel={panel} />
        </nav>
    );

    const brandLink = (compact: boolean) => (
        <Link href={panel.dashboardUrl} title={compact ? panel.brandName : undefined} className={`flex items-center gap-2 text-lg font-bold tracking-tight ${compact ? 'justify-center' : 'px-2'}`}>
            <BrandMark name={panel.brandName} brand={panel.brand} compact={compact} />
        </Link>
    );

    return (
        <div style={primaryStyle(panel.primaryColor, panel.theme)} className="polypanel-root min-h-screen bg-gray-50 font-sans text-gray-950">
            <Head title={`${title} - ${panel.brandName}`} />
            <BrandHead brand={panel.brand} />
            <ThemeHead theme={panel.theme} />
            <Toast />

            {open && (
                <div className="fixed inset-0 z-40 lg:hidden">
                    <div className="absolute inset-0 bg-black/50" onClick={() => setOpen(false)} />
                    <aside className="relative flex h-full w-72 flex-col gap-y-6 overflow-y-auto bg-surface px-4 py-6">
                        {brandLink(false)}
                        {panel.tenant && <TenantMenu tenant={panel.tenant} />}
                        {sidebar(false)}
                    </aside>
                </div>
            )}

            {!topNavigation && (
                <aside
                    data-collapsed={collapsed || undefined}
                    className={`fixed inset-y-0 start-0 hidden flex-col gap-y-6 overflow-y-auto border-e border-gray-200 bg-surface py-6 lg:flex ${collapsed ? 'w-20 px-3' : 'w-72 px-4'}`}
                >
                    {brandLink(collapsed)}
                    {panel.tenant && !collapsed && <TenantMenu tenant={panel.tenant} />}
                    {sidebar(collapsed)}
                    {collapsible && (
                        <button
                            type="button"
                            onClick={() => setCollapsed(!collapsed)}
                            aria-expanded={!collapsed}
                            title={collapsed ? t('Expand sidebar') : t('Collapse sidebar')}
                            className={`flex items-center gap-x-3 rounded-lg px-2 py-2 text-sm font-medium text-gray-500 hover:bg-gray-50 hover:text-gray-700 ${collapsed ? 'justify-center' : ''}`}
                        >
                            <Icon name={collapsed ? 'chevron-double-right' : 'chevron-double-left'} className="size-5 shrink-0 rtl:-scale-x-100" />
                            <span className={collapsed ? 'sr-only' : ''}>{collapsed ? t('Expand sidebar') : t('Collapse sidebar')}</span>
                        </button>
                    )}
                </aside>
            )}

            <div className={topNavigation ? '' : collapsed ? 'lg:ps-20' : 'lg:ps-72'}>
                <header className="sticky top-0 z-30 flex h-16 items-center gap-x-4 border-b border-gray-200 bg-surface/80 px-4 backdrop-blur sm:px-6 lg:px-8">
                    <button type="button" className="-m-2.5 p-2.5 text-gray-700 lg:hidden" onClick={() => setOpen(true)}>
                        <span className="sr-only">{t('Open sidebar')}</span>
                        <Icon name="bars-3" className="size-6" />
                    </button>
                    {topNavigation && (
                        <>
                            <div className="hidden shrink-0 lg:block">{brandLink(false)}</div>
                            <nav aria-label={t('Navigation')} className="hidden items-center gap-1 lg:flex">
                                <NavLink href={panel.dashboardUrl} icon="home" label={t('Dashboard')} active={panel.dashboardActive} />
                                {grouped.map(([group, items]) =>
                                    group ? (
                                        <TopNavGroup key={group} label={group} items={items} />
                                    ) : (
                                        items.map((item) => (
                                            <NavLink key={item.url} href={item.url} icon={item.icon} label={t(item.label)} active={item.active} external={item.external} newTab={item.newTab} badge={item.badge} />
                                        ))
                                    ),
                                )}
                            </nav>
                            {panel.tenant && (
                                <div className="hidden w-56 lg:block">
                                    <TenantMenu tenant={panel.tenant} />
                                </div>
                            )}
                        </>
                    )}
                    <RenderHook name="topbar.start" panel={panel} />
                    <div className="flex flex-1 items-center justify-end">
                        {panel.searchUrl ? <GlobalSearch url={panel.searchUrl} /> : !topNavigation && <span className="me-auto text-sm text-gray-500">{panel.brandName}</span>}
                    </div>
                    <RenderHook name="topbar.end" panel={panel} />
                    {panel.notifications && <NotificationBell config={panel.notifications} />}
                    <LanguageMenu />
                    <ThemeMenu labels={{ theme: t('Theme'), light: t('Light'), dark: t('Dark'), system: t('System') }} />
                    {panel.account && <UserMenu account={panel.account} />}
                </header>
                <main className="px-4 py-8 sm:px-6 lg:px-8">
                    <div className="mx-auto max-w-7xl space-y-6">
                        <RenderHook name="content.start" panel={panel} />
                        <div className="flex flex-wrap items-end justify-between gap-4">
                            <div>
                                {breadcrumbs.length > 0 && (
                                    <nav className="mb-2 flex items-center gap-2 text-sm text-gray-500">
                                        {breadcrumbs.map((crumb, index) => (
                                            <span key={index} className="flex items-center gap-2">
                                                {index > 0 && <span>/</span>}
                                                {crumb.url ? (
                                                    <Link href={crumb.url} className="hover:text-gray-700">
                                                        {crumb.label}
                                                    </Link>
                                                ) : (
                                                    crumb.label
                                                )}
                                            </span>
                                        ))}
                                    </nav>
                                )}
                                <h1 className="text-2xl font-bold tracking-tight sm:text-3xl">{title}</h1>
                            </div>
                            {actions && <div className="flex flex-wrap gap-3">{actions}</div>}
                        </div>
                        {sub ? (
                            <div className="flex flex-col gap-6 lg:flex-row lg:items-start">
                                <SubNavigation label={sub.label} items={sub.items} />
                                <div className="min-w-0 flex-1 space-y-6">{children}</div>
                            </div>
                        ) : (
                            children
                        )}
                        <RenderHook name="content.end" panel={panel} />
                        <RenderHook name="footer" panel={panel} />
                    </div>
                </main>
            </div>
        </div>
    );
}
