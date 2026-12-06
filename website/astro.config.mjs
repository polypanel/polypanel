// The PolyPanel website: a landing page, in English and Arabic, and the documentation from `docs/`,
// which `npm run sync` copies in before each build.
import starlight from '@astrojs/starlight';
import { defineConfig } from 'astro/config';

export default defineConfig({
    site: 'https://polypanel.github.io',
    base: '/polypanel',
    integrations: [
        starlight({
            title: 'PolyPanel',
            description: 'Filament-style admin panels for Laravel for Rust.',
            logo: { src: './src/assets/logo.svg' },
            favicon: '/favicon.svg',
            social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/polypanel/polypanel' }],
            editLink: { baseUrl: 'https://github.com/polypanel/polypanel/edit/main/' },
            customCss: ['./src/styles/polypanel.css'],
            defaultLocale: 'root',
            locales: {
                root: { label: 'English', lang: 'en' },
                // Pages without an Arabic version show the English one, with a notice.
                ar: { label: 'العربية', lang: 'ar', dir: 'rtl' },
            },
            sidebar: [
                {
                    label: 'Start here',
                    translations: { ar: 'ابدأ من هنا' },
                    items: ['docs/introduction', 'docs/getting-started'],
                },
                {
                    label: 'Building panels',
                    translations: { ar: 'بناء اللوحات' },
                    items: [
                        'docs/panels',
                        'docs/tenancy',
                        'docs/resources',
                        'docs/forms',
                        'docs/tables',
                        'docs/imports',
                        'docs/infolists',
                        'docs/actions',
                        'docs/notifications',
                        'docs/dashboard',
                        'docs/custom-pages',
                    ],
                },
                {
                    label: 'Extending and testing',
                    translations: { ar: 'التوسعة والاختبار' },
                    items: ['docs/plugins', 'docs/frontend', 'docs/testing'],
                },
                {
                    label: 'Project',
                    translations: { ar: 'المشروع' },
                    items: ['docs/releasing', 'docs/roadmap'],
                },
            ],
        }),
    ],
});
