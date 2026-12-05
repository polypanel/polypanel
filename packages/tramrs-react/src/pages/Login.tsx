import { Head, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { inputClasses } from '../components/fields';
import { useDocumentLanguage, useT } from '../components/i18n';
import { useTheme } from '../components/ThemeMenu';
import { RenderHook } from '../components/RenderHook';
import { primaryStyle } from '../components/theme';
import type { PanelProps } from '../types';

type Props = {
    panel: { brandName: string; primaryColor: string; hooks?: PanelProps['hooks'] };
    loginUrl: string;
};

export default function Login({ panel, loginUrl }: Props) {
    const form = useForm({ email: '', password: '', remember: false });

    useTheme();
    useDocumentLanguage();
    const t = useT();

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(loginUrl, { onFinish: () => form.reset('password') });
    }

    return (
        <div style={primaryStyle(panel.primaryColor)} className="tram-root flex min-h-screen items-center justify-center bg-gray-50 px-4 py-12 font-sans text-gray-950">
            <Head title={`${t('Sign in')} - ${panel.brandName}`} />
            <div className="w-full max-w-sm">
                <div className="mb-8 flex flex-col items-center gap-3 text-center">
                    <span className="grid size-12 place-items-center rounded-xl bg-(--tram-primary-600) text-lg font-bold text-white">{panel.brandName.charAt(0)}</span>
                    <h1 className="text-2xl font-bold tracking-tight">{t('Sign in to :brand', { brand: panel.brandName })}</h1>
                </div>
                <RenderHook name="login.form.before" panel={panel} />
                <form onSubmit={submit} className="space-y-5 rounded-2xl bg-surface p-8 shadow-sm ring-1 ring-gray-950/5">
                    <div>
                        <label htmlFor="email" className="mb-2 block text-sm font-medium">
                            {t('Email address')}
                        </label>
                        <input
                            id="email"
                            type="email"
                            autoComplete="username"
                            autoFocus
                            required
                            value={form.data.email}
                            onChange={(event) => form.setData('email', event.target.value)}
                            aria-invalid={Boolean(form.errors.email)}
                            className={`${inputClasses} ${form.errors.email ? 'ring-rose-500' : ''}`}
                        />
                        {form.errors.email && <p className="mt-2 text-sm text-rose-600">{form.errors.email}</p>}
                    </div>
                    <div>
                        <label htmlFor="password" className="mb-2 block text-sm font-medium">
                            {t('Password')}
                        </label>
                        <input
                            id="password"
                            type="password"
                            autoComplete="current-password"
                            required
                            value={form.data.password}
                            onChange={(event) => form.setData('password', event.target.value)}
                            className={inputClasses}
                        />
                        {form.errors.password && <p className="mt-2 text-sm text-rose-600">{form.errors.password}</p>}
                    </div>
                    <label className="flex items-center gap-2 text-sm text-gray-700">
                        <input
                            type="checkbox"
                            checked={form.data.remember}
                            onChange={(event) => form.setData('remember', event.target.checked)}
                            className="size-4 rounded border-gray-300 text-(--tram-primary-600) focus:ring-(--tram-primary-600)"
                        />
                        {t('Remember me')}
                    </label>
                    <button
                        type="submit"
                        disabled={form.processing}
                        className="w-full rounded-lg bg-(--tram-primary-600) px-3 py-2.5 text-sm font-semibold text-white shadow-sm hover:bg-(--tram-primary-500) disabled:opacity-60"
                    >
                        {form.processing ? t('Signing in…') : t('Sign in')}
                    </button>
                </form>
                <RenderHook name="login.form.after" panel={panel} />
            </div>
        </div>
    );
}
