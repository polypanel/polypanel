import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import type { EmailAuthentication as Props } from '../types';
import { Button } from './Button';
import { inputClasses } from './fields';
import { useT } from './i18n';

/** The profile page's section for codes sent by email: send a code, then type it to turn them on or off. */
export function EmailAuthentication({ email }: { email: Props }) {
    const t = useT();
    const send = useForm({});
    const confirm = useForm({ code: '' });
    const error = (confirm.errors as Record<string, string>).email_code ?? (send.errors as Record<string, string>).email_code;

    function submit(event: FormEvent) {
        event.preventDefault();
        confirm[email.enabled ? 'delete' : 'post'](email.url, { preserveScroll: true, onSuccess: () => confirm.reset('code') });
    }

    return (
        <section className="rounded-xl bg-surface shadow-sm ring-1 ring-gray-950/5">
            <header className="flex items-start justify-between gap-4 border-b border-gray-200 px-6 py-4">
                <div>
                    <h2 className="text-base font-semibold">{t('Email codes')}</h2>
                    <p className="mt-1 text-sm text-gray-500">{t('Ask for a code sent to your email address when you sign in.')}</p>
                </div>
                <span
                    className={`shrink-0 rounded-md px-2 py-1 text-xs font-medium ring-1 ${email.enabled ? 'bg-emerald-50 text-emerald-700 ring-emerald-600/20' : 'bg-gray-50 text-gray-600 ring-gray-500/10'}`}
                >
                    {email.enabled ? t('Enabled') : t('Disabled')}
                </span>
            </header>
            <form onSubmit={submit} className="space-y-3 p-6">
                <p className="text-sm text-gray-700">
                    {email.enabled ? t('To turn email codes off, send yourself a code and enter it.') : t('To turn email codes on, send yourself a code and enter it.')}
                </p>
                <div className="flex flex-wrap items-end gap-3">
                    <div className="min-w-40 flex-1">
                        <label htmlFor="email_code" className="mb-2 block text-sm font-medium text-gray-950">
                            {t('Code')}
                        </label>
                        <input
                            id="email_code"
                            inputMode="numeric"
                            autoComplete="one-time-code"
                            value={confirm.data.code}
                            onChange={(event) => confirm.setData('code', event.target.value)}
                            aria-invalid={Boolean(error)}
                            className={`${inputClasses} ${error ? 'ring-rose-500' : ''}`}
                        />
                    </div>
                    <Button type="button" variant="secondary" disabled={send.processing} onClick={() => send.post(email.sendUrl, { preserveScroll: true })}>
                        {t('Send code')}
                    </Button>
                    <Button type="submit" variant={email.enabled ? 'danger' : 'primary'} disabled={confirm.processing}>
                        {email.enabled ? t('Disable') : t('Enable')}
                    </Button>
                </div>
                {error && <p className="text-sm text-rose-600">{error}</p>}
            </form>
        </section>
    );
}
