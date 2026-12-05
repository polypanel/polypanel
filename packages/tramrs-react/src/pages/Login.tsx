import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { AuthButton, AuthField, AuthLayout, AuthLink } from '../components/AuthLayout';
import { useT } from '../components/i18n';
import { RenderHook } from '../components/RenderHook';
import type { PanelProps } from '../types';

type Props = {
    panel: { brandName: string; primaryColor: string; hooks?: PanelProps['hooks'] };
    loginUrl: string;
    registerUrl?: string | null;
    passwordRequestUrl?: string | null;
};

export default function Login({ panel, loginUrl, registerUrl, passwordRequestUrl }: Props) {
    const form = useForm({ email: '', password: '', remember: false });
    const t = useT();

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(loginUrl, { onFinish: () => form.reset('password') });
    }

    return (
        <AuthLayout
            panel={panel}
            title={t('Sign in')}
            heading={t('Sign in to :brand', { brand: panel.brandName })}
            description={
                registerUrl && (
                    <>
                        {t('or')} <AuthLink href={registerUrl}>{t('create an account')}</AuthLink>
                    </>
                )
            }
            before={<RenderHook name="login.form.before" panel={panel} />}
            after={<RenderHook name="login.form.after" panel={panel} />}
        >
            <form onSubmit={submit} className="space-y-5">
                <AuthField
                    id="email"
                    type="email"
                    label={t('Email address')}
                    autoComplete="username"
                    autoFocus
                    value={form.data.email}
                    onChange={(value) => form.setData('email', value)}
                    error={form.errors.email}
                />
                <AuthField
                    id="password"
                    type="password"
                    label={t('Password')}
                    autoComplete="current-password"
                    value={form.data.password}
                    onChange={(value) => form.setData('password', value)}
                    error={form.errors.password}
                    aside={
                        passwordRequestUrl && (
                            <span className="text-sm">
                                <AuthLink href={passwordRequestUrl}>{t('Forgot your password?')}</AuthLink>
                            </span>
                        )
                    }
                />
                <label className="flex items-center gap-2 text-sm text-gray-700">
                    <input
                        type="checkbox"
                        checked={form.data.remember}
                        onChange={(event) => form.setData('remember', event.target.checked)}
                        className="size-4 rounded border-gray-300 text-(--tram-primary-600) focus:ring-(--tram-primary-600)"
                    />
                    {t('Remember me')}
                </label>
                <AuthButton processing={form.processing} label={t('Sign in')} busyLabel={t('Signing in…')} />
            </form>
        </AuthLayout>
    );
}
