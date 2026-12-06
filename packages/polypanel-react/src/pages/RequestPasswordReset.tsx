import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { AuthButton, AuthField, AuthLayout, AuthLink, type GuestPanel } from '../components/AuthLayout';
import { useT } from '../components/i18n';

type Props = {
    panel: GuestPanel;
    requestUrl: string;
    loginUrl: string;
};

export default function RequestPasswordReset({ panel, requestUrl, loginUrl }: Props) {
    const form = useForm({ email: '' });
    const t = useT();

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(requestUrl);
    }

    return (
        <AuthLayout
            panel={panel}
            title={t('Forgot your password?')}
            heading={t('Forgot your password?')}
            description={t("Enter your email address and we'll send you a link to choose a new password.")}
            after={
                <p className="mt-6 text-center text-sm">
                    <AuthLink href={loginUrl}>{t('Back to sign in')}</AuthLink>
                </p>
            }
        >
            <form onSubmit={submit} className="space-y-5">
                <AuthField
                    id="email"
                    type="email"
                    label={t('Email address')}
                    autoComplete="email"
                    autoFocus
                    value={form.data.email}
                    onChange={(value) => form.setData('email', value)}
                    error={form.errors.email}
                />
                <AuthButton processing={form.processing} label={t('Send reset link')} busyLabel={t('Sending…')} />
            </form>
        </AuthLayout>
    );
}
