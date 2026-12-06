import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { AppAuthentication } from '../components/AppAuthentication';
import { Button } from '../components/Button';
import { EmailAuthentication } from '../components/EmailAuthentication';
import { inputClasses } from '../components/fields';
import { useT } from '../components/i18n';
import { Layout } from '../components/Layout';
import { PasswordInput } from '../components/password';
import { useUnsavedChangesAlert } from '../components/unsaved';
import type { AppAuthentication as AppAuthenticationProps, EmailAuthentication as EmailAuthenticationProps, PanelProps } from '../types';

type Props = {
    panel: PanelProps;
    profile: { name: string | null; email: string | null };
    profileUrl: string;
    mfa?: AppAuthenticationProps | null;
    emailMfa?: EmailAuthenticationProps | null;
};

type ProfileForm = {
    name: string;
    email: string;
    current_password: string;
    password: string;
    password_confirmation: string;
};

export default function EditProfile({ panel, profile, profileUrl, mfa, emailMfa }: Props) {
    const t = useT();
    const form = useForm<ProfileForm>({
        name: profile.name ?? '',
        email: profile.email ?? '',
        current_password: '',
        password: '',
        password_confirmation: '',
    });
    useUnsavedChangesAlert(form.isDirty);

    function submit(event: FormEvent) {
        event.preventDefault();
        form.put(profileUrl, {
            preserveScroll: true,
            // Back to what's saved: a new email address waits for its link.
            onSuccess: (page) => {
                const saved = (page.props as unknown as Props).profile;
                form.setDefaults({ name: saved.name ?? '', email: saved.email ?? '', current_password: '', password: '', password_confirmation: '' });
                form.reset();
            },
        });
    }

    const field = (name: keyof ProfileForm, label: string, type = 'text', autoComplete?: string) => (
        <div>
            <label htmlFor={name} className="mb-2 block text-sm font-medium text-gray-950">
                {t(label)}
            </label>
            {type === 'password' ? (
                <PasswordInput
                    id={name}
                    autoComplete={autoComplete}
                    value={form.data[name]}
                    onChange={(event) => form.setData(name, event.target.value)}
                    aria-invalid={Boolean(form.errors[name])}
                    className={`${inputClasses} ${form.errors[name] ? 'ring-rose-500' : ''}`}
                />
            ) : (
                <input
                    id={name}
                    type={type}
                    autoComplete={autoComplete}
                    value={form.data[name]}
                    onChange={(event) => form.setData(name, event.target.value)}
                    aria-invalid={Boolean(form.errors[name])}
                    className={`${inputClasses} ${form.errors[name] ? 'ring-rose-500' : ''}`}
                />
            )}
            {form.errors[name] && <p className="mt-2 text-sm text-rose-600">{form.errors[name]}</p>}
        </div>
    );

    return (
        <Layout panel={panel} title={t('Profile')} breadcrumbs={[{ label: t('Profile') }]}>
            <form onSubmit={submit} className="max-w-2xl space-y-6">
                <section className="rounded-xl bg-surface shadow-sm ring-1 ring-gray-950/5">
                    <header className="border-b border-gray-200 px-6 py-4">
                        <h2 className="text-base font-semibold">{t('Profile')}</h2>
                        <p className="mt-1 text-sm text-gray-500">{t('Your name and the email address you sign in with.')}</p>
                    </header>
                    <div className="grid gap-6 p-6 sm:grid-cols-2">
                        {field('name', 'Name', 'text', 'name')}
                        {field('email', 'Email address', 'email', 'username')}
                    </div>
                </section>
                <section className="rounded-xl bg-surface shadow-sm ring-1 ring-gray-950/5">
                    <header className="border-b border-gray-200 px-6 py-4">
                        <h2 className="text-base font-semibold">{t('Password')}</h2>
                        <p className="mt-1 text-sm text-gray-500">{t('Leave these blank to keep your current password.')}</p>
                    </header>
                    <div className="grid gap-6 p-6 sm:grid-cols-2">
                        <div className="sm:col-span-2">{field('current_password', 'Current password', 'password', 'current-password')}</div>
                        {field('password', 'New password', 'password', 'new-password')}
                        {field('password_confirmation', 'Confirm new password', 'password', 'new-password')}
                    </div>
                </section>
                <Button type="submit" disabled={form.processing}>
                    {form.processing ? t('Saving…') : t('Save changes')}
                </Button>
            </form>
            {mfa && (
                <div className="mt-6 max-w-2xl">
                    <AppAuthentication mfa={mfa} />
                </div>
            )}
            {emailMfa && (
                <div className="mt-6 max-w-2xl">
                    <EmailAuthentication email={emailMfa} />
                </div>
            )}
        </Layout>
    );
}
