import { Head, Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import type { Brand, Notification, PanelTheme } from '../types';
import { BrandHead, BrandMark } from './Brand';
import { inputClasses } from './fields';
import { useDocumentLanguage } from './i18n';
import { Icon } from './Icon';
import { PasswordInput } from './password';
import { ThemeHead } from './ThemeHead';
import { useTheme } from './ThemeMenu';
import { primaryStyle, usePrimaryColor } from './theme';

export type GuestPanel = { brandName: string; brand?: Brand; primaryColor: string; theme?: PanelTheme };

type Props = {
    panel: GuestPanel;
    title: string;
    heading: string;
    description?: ReactNode;
    /** Shown above the card, such as the login form's render hook. */
    before?: ReactNode;
    /** Shown below the card, such as links to the other guest pages. */
    after?: ReactNode;
    children: ReactNode;
};

/** The centered card of the pages guests see: sign in, register, and reset a password. */
export function AuthLayout({ panel, title, heading, description, before, after, children }: Props) {
    useTheme();
    useDocumentLanguage();
    usePrimaryColor(panel.primaryColor, panel.theme);
    const flash = usePage().flash as Record<string, unknown> | undefined;
    const notification = flash?.polypanel as Notification | undefined;

    return (
        <div style={primaryStyle(panel.primaryColor, panel.theme)} className="polypanel-root flex min-h-screen items-center justify-center bg-gray-50 px-4 py-12 font-sans text-gray-950">
            <Head title={`${title} - ${panel.brandName}`} />
            <BrandHead brand={panel.brand} />
            <ThemeHead theme={panel.theme} />
            <div className="w-full max-w-sm">
                <div className="mb-8 flex flex-col items-center gap-3 text-center">
                    <BrandMark name={panel.brandName} brand={panel.brand} size="lg" />
                    <h1 className="text-2xl font-bold tracking-tight">{heading}</h1>
                    {description && <p className="text-sm text-gray-600">{description}</p>}
                </div>
                {notification && (
                    <div
                        role="status"
                        className={`mb-4 flex items-start gap-3 rounded-xl p-4 text-sm ring-1 ${notification.type === 'success' ? 'bg-emerald-50 text-emerald-800 ring-emerald-600/20' : 'bg-rose-50 text-rose-800 ring-rose-600/20'}`}
                    >
                        <Icon name={notification.type === 'success' ? 'check-circle' : 'x-circle'} className="size-5 shrink-0" />
                        <p>{notification.message}</p>
                    </div>
                )}
                {before}
                <div className="space-y-5 rounded-2xl bg-surface p-8 shadow-sm ring-1 ring-gray-950/5">{children}</div>
                {after}
            </div>
        </div>
    );
}

type FieldProps = {
    id: string;
    label: string;
    type?: string;
    value: string;
    onChange: (value: string) => void;
    error?: string;
    autoComplete?: string;
    autoFocus?: boolean;
    required?: boolean;
    /** Shown beside the label, such as a "Forgot your password?" link. */
    aside?: ReactNode;
};

/** A labeled input with its validation error. */
export function AuthField({ id, label, type = 'text', value, onChange, error, autoComplete, autoFocus, required = true, aside }: FieldProps) {
    return (
        <div>
            <div className="mb-2 flex items-center justify-between gap-2">
                <label htmlFor={id} className="block text-sm font-medium">
                    {label}
                </label>
                {aside}
            </div>
            {type === 'password' ? (
                <PasswordInput
                    id={id}
                    autoComplete={autoComplete}
                    autoFocus={autoFocus}
                    required={required}
                    value={value}
                    onChange={(event) => onChange(event.target.value)}
                    aria-invalid={Boolean(error)}
                    className={`${inputClasses} ${error ? 'ring-rose-500' : ''}`}
                />
            ) : (
                <input
                    id={id}
                    type={type}
                    autoComplete={autoComplete}
                    autoFocus={autoFocus}
                    required={required}
                    value={value}
                    onChange={(event) => onChange(event.target.value)}
                    aria-invalid={Boolean(error)}
                    className={`${inputClasses} ${error ? 'ring-rose-500' : ''}`}
                />
            )}
            {error && <p className="mt-2 text-sm text-rose-600">{error}</p>}
        </div>
    );
}

/** The card's full-width submit button. */
export function AuthButton({ processing, label, busyLabel }: { processing: boolean; label: string; busyLabel?: string }) {
    return (
        <button
            type="submit"
            disabled={processing}
            className="w-full rounded-lg bg-(--polypanel-primary-600) px-3 py-2.5 text-sm font-semibold text-white shadow-sm hover:bg-(--polypanel-primary-500) disabled:opacity-60"
        >
            {processing && busyLabel ? busyLabel : label}
        </button>
    );
}

/** A small link in the primary color, for moving between the guest pages. */
export function AuthLink({ href, children }: { href: string; children: ReactNode }) {
    return (
        <Link href={href} className="font-semibold text-(--polypanel-primary-600) hover:text-(--polypanel-primary-500)">
            {children}
        </Link>
    );
}
