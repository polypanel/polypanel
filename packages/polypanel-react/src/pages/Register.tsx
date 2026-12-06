import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { AuthButton, AuthField, AuthLayout, AuthLink, type GuestPanel } from '../components/AuthLayout';
import { useT } from '../components/i18n';

type Props = {
    panel: GuestPanel;
    registerUrl: string;
    loginUrl: string;
};

export default function Register({ panel, registerUrl, loginUrl }: Props) {
    const form = useForm({ name: '', email: '', password: '', password_confirmation: '' });
    const t = useT();

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(registerUrl, { onFinish: () => form.reset('password', 'password_confirmation') });
    }

    return (
        <AuthLayout
            panel={panel}
            title={t('Create an account')}
            heading={t('Create an account')}
            description={
                <>
                    {t('or')} <AuthLink href={loginUrl}>{t('sign in to your account')}</AuthLink>
                </>
            }
        >
            <form onSubmit={submit} className="space-y-5">
                <AuthField id="name" label={t('Name')} autoComplete="name" autoFocus value={form.data.name} onChange={(value) => form.setData('name', value)} error={form.errors.name} />
                <AuthField
                    id="email"
                    type="email"
                    label={t('Email address')}
                    autoComplete="email"
                    value={form.data.email}
                    onChange={(value) => form.setData('email', value)}
                    error={form.errors.email}
                />
                <AuthField
                    id="password"
                    type="password"
                    label={t('Password')}
                    autoComplete="new-password"
                    value={form.data.password}
                    onChange={(value) => form.setData('password', value)}
                    error={form.errors.password}
                />
                <AuthField
                    id="password_confirmation"
                    type="password"
                    label={t('Confirm password')}
                    autoComplete="new-password"
                    value={form.data.password_confirmation}
                    onChange={(value) => form.setData('password_confirmation', value)}
                    error={form.errors.password_confirmation}
                />
                <AuthButton processing={form.processing} label={t('Sign up')} busyLabel={t('Signing up…')} />
            </form>
        </AuthLayout>
    );
}
