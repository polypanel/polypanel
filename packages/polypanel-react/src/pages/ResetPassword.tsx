import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { AuthButton, AuthField, AuthLayout, AuthLink, type GuestPanel } from '../components/AuthLayout';
import { useT } from '../components/i18n';

type Props = {
    panel: GuestPanel;
    token: string;
    email: string;
    resetUrl: string;
    loginUrl: string;
};

export default function ResetPassword({ panel, token, email, resetUrl, loginUrl }: Props) {
    const form = useForm({ token, email, password: '', password_confirmation: '' });
    const t = useT();

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(resetUrl, { onFinish: () => form.reset('password', 'password_confirmation') });
    }

    return (
        <AuthLayout
            panel={panel}
            title={t('Reset your password')}
            heading={t('Reset your password')}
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
                    value={form.data.email}
                    onChange={(value) => form.setData('email', value)}
                    error={form.errors.email || form.errors.token}
                />
                <AuthField
                    id="password"
                    type="password"
                    label={t('New password')}
                    autoComplete="new-password"
                    autoFocus
                    value={form.data.password}
                    onChange={(value) => form.setData('password', value)}
                    error={form.errors.password}
                />
                <AuthField
                    id="password_confirmation"
                    type="password"
                    label={t('Confirm new password')}
                    autoComplete="new-password"
                    value={form.data.password_confirmation}
                    onChange={(value) => form.setData('password_confirmation', value)}
                    error={form.errors.password_confirmation}
                />
                <AuthButton processing={form.processing} label={t('Reset password')} busyLabel={t('Saving…')} />
            </form>
        </AuthLayout>
    );
}
