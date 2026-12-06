import { Link } from '@inertiajs/react';
import type { ButtonHTMLAttributes, ReactNode } from 'react';

import { Icon } from './Icon';

type Variant = 'primary' | 'secondary' | 'danger';

const variants: Record<Variant, string> = {
    primary: 'bg-(--polypanel-primary-600) text-white shadow-sm hover:bg-(--polypanel-primary-500) focus-visible:outline-(--polypanel-primary-600)',
    secondary: 'bg-surface text-gray-900 shadow-sm ring-1 ring-gray-300 ring-inset hover:bg-gray-50',
    danger: 'bg-rose-600 text-white shadow-sm hover:bg-rose-500 focus-visible:outline-rose-600',
};

const base =
    'inline-flex items-center justify-center gap-1.5 rounded-lg px-3 py-2 text-sm font-semibold focus-visible:outline-2 focus-visible:outline-offset-2 disabled:cursor-not-allowed disabled:opacity-60';

type Props = { variant?: Variant; icon?: string; children: ReactNode };

export function Button({ variant = 'primary', icon, children, className = '', ...props }: Props & ButtonHTMLAttributes<HTMLButtonElement>) {
    return (
        <button type="button" {...props} className={`${base} ${variants[variant]} ${className}`}>
            {icon && <Icon name={icon} className="-ms-0.5 size-4" />}
            {children}
        </button>
    );
}

export function ButtonLink({ variant = 'primary', icon, children, href }: Props & { href: string }) {
    return (
        <Link href={href} className={`${base} ${variants[variant]}`}>
            {icon && <Icon name={icon} className="-ms-0.5 size-4" />}
            {children}
        </Link>
    );
}

/** A plain link styled as a button, for downloads and other non-Inertia URLs. */
export function ButtonAnchor({ variant = 'primary', icon, children, href }: Props & { href: string }) {
    return (
        <a href={href} className={`${base} ${variants[variant]}`}>
            {icon && <Icon name={icon} className="-ms-0.5 size-4" />}
            {children}
        </a>
    );
}
