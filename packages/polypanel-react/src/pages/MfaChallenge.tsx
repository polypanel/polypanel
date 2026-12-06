import { router, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { AuthButton, AuthField, AuthLayout, type GuestPanel } from '../components/AuthLayout';
import { useT } from '../components/i18n';
import type { PanelProps } from '../types';

type Props = {
    panel: GuestPanel & { hooks?: PanelProps['hooks'] };
    challengeUrl: string;
    logoutUrl: string;
    /** The ways the user can get a code. */
    providers?: { app: boolean; email: boolean };
    /** Where to ask for a new code by email. */
    emailUrl?: string | null;
};

type Mode = 'app' | 'email' | 'recovery';

/** The second step of logging in: a code from the user's authenticator app, a code sent by email, or a recovery code. */
export default function MfaChallenge({ panel, challengeUrl, logoutUrl, providers = { app: true, email: false }, emailUrl }: Props) {
    const t = useT();
    const [mode, setMode] = useState<Mode>(providers.app ? 'app' : 'email');
    const [sending, setSending] = useState(false);
    const form = useForm({ code: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(challengeUrl, { onFinish: () => form.reset('code') });
    }

    function switchTo(next: Mode) {
        setMode(next);
        form.reset('code');
        form.clearErrors();
    }

    function sendEmail() {
        if (!emailUrl) return;
        switchTo('email');
        setSending(true);
        router.post(emailUrl, {}, { preserveState: true, onError: (errors) => form.setError('code', errors.code), onFinish: () => setSending(false) });
    }

    const description = {
        app: t('Enter the code from your authenticator app.'),
        email: t('Enter the code we sent to your email address.'),
        recovery: t('Enter one of your recovery codes.'),
    }[mode];
    const link = 'font-medium text-(--polypanel-primary-600) hover:text-(--polypanel-primary-500) disabled:opacity-50';

    return (
        <AuthLayout panel={panel} title={t('Two-factor authentication')} heading={t('Two-factor authentication')} description={description}>
            <form onSubmit={submit} className="space-y-5">
                <AuthField
                    id="code"
                    label={mode === 'recovery' ? t('Recovery code') : t('Code')}
                    autoComplete="one-time-code"
                    autoFocus
                    value={form.data.code}
                    onChange={(value) => form.setData('code', value)}
                    error={form.errors.code}
                />
                <AuthButton processing={form.processing} label={t('Verify')} busyLabel={t('Verifying…')} />
            </form>
            <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 text-sm">
                <div className="flex flex-wrap gap-x-4 gap-y-2">
                    {providers.app && mode !== 'app' && (
                        <button type="button" onClick={() => switchTo('app')} className={link}>
                            {t('Use your authenticator app')}
                        </button>
                    )}
                    {providers.email && emailUrl && (
                        <button type="button" onClick={sendEmail} disabled={sending} className={link}>
                            {mode === 'email' ? t('Send a new code') : t('Email me a code')}
                        </button>
                    )}
                    {providers.app && mode !== 'recovery' && (
                        <button type="button" onClick={() => switchTo('recovery')} className={link}>
                            {t('Use a recovery code')}
                        </button>
                    )}
                </div>
                <button type="button" onClick={() => router.post(logoutUrl)} className="text-gray-500 hover:text-gray-700">
                    {t('Sign out')}
                </button>
            </div>
        </AuthLayout>
    );
}
