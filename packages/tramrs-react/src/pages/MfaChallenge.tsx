import { router, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { AuthButton, AuthField, AuthLayout } from '../components/AuthLayout';
import { useT } from '../components/i18n';
import type { PanelProps } from '../types';

type Props = {
    panel: { brandName: string; primaryColor: string; hooks?: PanelProps['hooks'] };
    challengeUrl: string;
    logoutUrl: string;
};

/** The second step of logging in: a code from the user's authenticator app, or a recovery code. */
export default function MfaChallenge({ panel, challengeUrl, logoutUrl }: Props) {
    const t = useT();
    const [recovery, setRecovery] = useState(false);
    const form = useForm({ code: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(challengeUrl, { onFinish: () => form.reset('code') });
    }

    return (
        <AuthLayout
            panel={panel}
            title={t('Two-factor authentication')}
            heading={t('Two-factor authentication')}
            description={recovery ? t('Enter one of your recovery codes.') : t('Enter the code from your authenticator app.')}
        >
            <form onSubmit={submit} className="space-y-5">
                <AuthField
                    id="code"
                    label={recovery ? t('Recovery code') : t('Code')}
                    autoComplete="one-time-code"
                    autoFocus
                    value={form.data.code}
                    onChange={(value) => form.setData('code', value)}
                    error={form.errors.code}
                />
                <AuthButton processing={form.processing} label={t('Verify')} busyLabel={t('Verifying…')} />
            </form>
            <div className="flex items-center justify-between gap-4 text-sm">
                <button
                    type="button"
                    onClick={() => {
                        setRecovery(!recovery);
                        form.reset('code');
                        form.clearErrors();
                    }}
                    className="font-medium text-(--tram-primary-600) hover:text-(--tram-primary-500)"
                >
                    {recovery ? t('Use your authenticator app') : t('Use a recovery code')}
                </button>
                <button type="button" onClick={() => router.post(logoutUrl)} className="text-gray-500 hover:text-gray-700">
                    {t('Sign out')}
                </button>
            </div>
        </AuthLayout>
    );
}
