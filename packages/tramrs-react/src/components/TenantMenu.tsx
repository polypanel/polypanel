import { Link } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import type { TenantMenu as Menu } from '../types';
import { useT } from './i18n';
import { Icon } from './Icon';

/** The current tenant at the top of the sidebar, and a menu to switch to another. */
export function TenantMenu({ tenant }: { tenant: Menu }) {
    const t = useT();
    const [open, setOpen] = useState(false);
    const menu = useRef<HTMLDivElement>(null);

    useEffect(() => {
        if (!open) return;
        const close = (event: MouseEvent | KeyboardEvent) => {
            if (event instanceof KeyboardEvent ? event.key === 'Escape' : !menu.current?.contains(event.target as Node)) setOpen(false);
        };
        document.addEventListener('mousedown', close);
        document.addEventListener('keydown', close);
        return () => {
            document.removeEventListener('mousedown', close);
            document.removeEventListener('keydown', close);
        };
    }, [open]);

    return (
        <div ref={menu} className="relative">
            <button
                type="button"
                onClick={() => setOpen(!open)}
                aria-expanded={open}
                aria-haspopup="menu"
                className="flex w-full items-center gap-3 rounded-lg px-2 py-2 text-start ring-1 ring-gray-200 hover:bg-gray-50"
            >
                <span className="grid size-8 shrink-0 place-items-center rounded-md bg-gray-100 text-sm font-semibold text-gray-700">{tenant.name.charAt(0)}</span>
                <span className="min-w-0 flex-1">
                    <span className="block text-xs text-gray-500">{t(tenant.label)}</span>
                    <span className="block truncate text-sm font-medium text-gray-950">{tenant.name}</span>
                </span>
                <Icon name="chevron-up-down" className="size-5 shrink-0 text-gray-400" />
            </button>
            {open && (
                <div role="menu" className="absolute inset-x-0 top-full z-50 mt-1 rounded-lg bg-surface p-1 shadow-lg ring-1 ring-gray-950/5">
                    {tenant.tenants.map((item) => (
                        <Link
                            key={item.url}
                            href={item.url}
                            role="menuitem"
                            aria-current={item.current ? 'true' : undefined}
                            onClick={() => setOpen(false)}
                            className={`flex items-center gap-3 rounded-md px-2 py-2 text-sm hover:bg-gray-50 ${item.current ? 'font-semibold text-(--tram-primary-600)' : 'text-gray-700'}`}
                        >
                            <span className="grid size-6 shrink-0 place-items-center rounded bg-gray-100 text-xs font-semibold text-gray-700">{item.name.charAt(0)}</span>
                            <span className="flex-1 truncate">{item.name}</span>
                            {item.current && <Icon name="check" className="size-4" />}
                        </Link>
                    ))}
                </div>
            )}
        </div>
    );
}
