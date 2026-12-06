import { router, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { AuthButton, AuthLayout, type GuestPanel } from '../components/AuthLayout';
import { Emphasis, useT } from '../components/i18n';

type Props = {
    panel: GuestPanel;
    email: string | null;
    sendUrl: string;
    logoutUrl: string;
};

export default function EmailVerificationPrompt({ panel, email, sendUrl, logoutUrl }: Props) {
    const form = useForm({});
    const t = useT();

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(sendUrl);
    }

    return (
        <AuthLayout
            panel={panel}
            title={t('Verify your email address')}
            heading={t('Verify your email address')}
            after={
                <p className="mt-6 text-center text-sm">
                    <button type="button" onClick={() => router.post(logoutUrl)} className="font-semibold text-gray-600 hover:text-gray-900">
                        {t('Sign out')}
                    </button>
                </p>
            }
        >
            <p className="text-sm text-gray-700">
                {email ? <Emphasis text={t("We've sent a link to :name. Open it to verify your email address.")} name={email} /> : t("We've sent you a link. Open it to verify your email address.")}
            </p>
            <form onSubmit={submit}>
                <AuthButton processing={form.processing} label={t('Send another link')} busyLabel={t('Sending…')} />
            </form>
        </AuthLayout>
    );
}
