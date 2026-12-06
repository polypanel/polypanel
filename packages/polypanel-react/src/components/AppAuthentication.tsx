import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import type { AppAuthentication as Props } from '../types';
import { Button } from './Button';
import { inputClasses } from './fields';
import { useT } from './i18n';

/** The profile page's authenticator app section: set one up, see recovery codes, or turn it off. */
export function AppAuthentication({ mfa }: { mfa: Props }) {
    const t = useT();
    const enable = useForm({ code: '' });
    const disable = useForm({ code: '' });
    const regenerate = useForm({ code: '' });

    function submit(event: FormEvent, form: typeof enable, method: 'post' | 'delete', url: string) {
        event.preventDefault();
        form[method](url, { preserveScroll: true, onSuccess: () => form.reset('code') });
    }

    const codeField = (form: typeof enable, id: string, label: string, error?: string) => (
        <div className="flex-1">
            <label htmlFor={id} className="mb-2 block text-sm font-medium text-gray-950">
                {label}
            </label>
            <input
                id={id}
                inputMode="text"
                autoComplete="one-time-code"
                value={form.data.code}
                onChange={(event) => form.setData('code', event.target.value)}
                aria-invalid={Boolean(error)}
                className={`${inputClasses} ${error ? 'ring-rose-500' : ''}`}
            />
            {error && <p className="mt-2 text-sm text-rose-600">{error}</p>}
        </div>
    );

    return (
        <section className="rounded-xl bg-surface shadow-sm ring-1 ring-gray-950/5">
            <header className="flex items-start justify-between gap-4 border-b border-gray-200 px-6 py-4">
                <div>
                    <h2 className="text-base font-semibold">{t('Authenticator app')}</h2>
                    <p className="mt-1 text-sm text-gray-500">{t('Ask for a code from an app on your phone when you sign in.')}</p>
                </div>
                <span
                    className={`shrink-0 rounded-md px-2 py-1 text-xs font-medium ring-1 ${mfa.enabled ? 'bg-emerald-50 text-emerald-700 ring-emerald-600/20' : 'bg-gray-50 text-gray-600 ring-gray-500/10'}`}
                >
                    {mfa.enabled ? t('Enabled') : t('Disabled')}
                </span>
            </header>

            {mfa.recoveryCodes && (
                <div className="border-b border-gray-200 p-6">
                    <h3 className="text-sm font-semibold">{t('Recovery codes')}</h3>
                    <p className="mt-1 text-sm text-gray-500">{t('Keep these somewhere safe. Each one signs you in once if you lose your phone. They won’t be shown again.')}</p>
                    <ul dir="ltr" className="mt-4 grid grid-cols-2 gap-2 rounded-lg bg-gray-50 p-4 font-mono text-sm sm:grid-cols-4">
                        {mfa.recoveryCodes.map((code) => (
                            <li key={code}>{code}</li>
                        ))}
                    </ul>
                </div>
            )}

            {mfa.setup && (
                <form onSubmit={(event) => submit(event, enable, 'post', mfa.url)} className="grid gap-6 p-6 sm:grid-cols-[auto_1fr]">
                    <div
                        className="size-48 rounded-lg bg-white p-2 ring-1 ring-gray-200 [&_svg]:size-full"
                        role="img"
                        aria-label={t('QR code')}
                        dangerouslySetInnerHTML={{ __html: mfa.setup.qrCode }}
                    />
                    <div className="space-y-4">
                        <p className="text-sm text-gray-700">{t('Scan the QR code with your authenticator app, or enter this key, then type the code it shows.')}</p>
                        <p dir="ltr" className="rounded-lg bg-gray-50 px-3 py-2 font-mono text-sm break-all text-gray-800">
                            {mfa.setup.secret}
                        </p>
                        <div className="flex items-end gap-3">
                            {codeField(enable, 'mfa_code', t('Code'), enable.errors.code)}
                            <Button type="submit" disabled={enable.processing}>
                                {t('Enable')}
                            </Button>
                        </div>
                    </div>
                </form>
            )}

            {mfa.enabled && (
                <div className="divide-y divide-gray-200">
                    <form onSubmit={(event) => submit(event, regenerate, 'post', mfa.recoveryCodesUrl)} className="space-y-3 p-6">
                        <p className="text-sm text-gray-700">{t(':count recovery codes left.', { count: mfa.recoveryCodesLeft })}</p>
                        <div className="flex items-end gap-3">
                            {codeField(regenerate, 'recovery_code', t('Code'), (regenerate.errors as Record<string, string>).recovery_code)}
                            <Button type="submit" variant="secondary" disabled={regenerate.processing}>
                                {t('New recovery codes')}
                            </Button>
                        </div>
                    </form>
                    {!mfa.required && (
                        <form onSubmit={(event) => submit(event, disable, 'delete', mfa.url)} className="space-y-3 p-6">
                            <p className="text-sm text-gray-700">{t('To turn the app off, enter a code from it or a recovery code.')}</p>
                            <div className="flex items-end gap-3">
                                {codeField(disable, 'disable_code', t('Code'), (disable.errors as Record<string, string>).disable_code)}
                                <Button type="submit" variant="danger" disabled={disable.processing}>
                                    {t('Disable')}
                                </Button>
                            </div>
                        </form>
                    )}
                </div>
            )}
        </section>
    );
}
