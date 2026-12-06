# The React package

`@polypanel/react` holds the pages PolyPanel renders and the components they're made of. The pages are plain
React and Tailwind, so they follow your app's build and fonts.

## Page files

Inertia finds pages in your `resources/js/pages`, so PolyPanel's pages need one-line files there, which
`polypanel:install` writes:

```tsx
// resources/js/pages/PolyPanel/ListRecords.tsx
export { default } from '@polypanel/react/pages/ListRecords';
```

The pages are `Dashboard`, `ListRecords`, `CreateRecord`, `EditRecord`, `ViewRecord`,
`ManageRelatedRecords`, `Login`,
`Register`, `RequestPasswordReset`, `ResetPassword`, `EmailVerificationPrompt`, and `EditProfile`. To change one, replace its file with your own component.

## Styles

Import the theme after Tailwind, and let Tailwind scan the package's classes:

```css
@import 'tailwindcss';
@import '@polypanel/react/theme.css';

@source '../../node_modules/@polypanel/react/src';
```

The theme adds a `surface` color (cards, menus and inputs: `bg-surface`), and the colors
charts use for their series, `--polypanel-series-1` to `--polypanel-series-8`. The panel's `primary_color`
sets the `--polypanel-primary-*` variables.

## Dark mode

Dark mode follows a `dark` class on `<html>`, which the theme menu sets. The dark theme redefines
the colors the components use, so your own pages that use the gray scale and `bg-surface` turn
dark too, without `dark:` classes.

To avoid a flash of the light theme while the page loads, set the class before the first paint,
in your HTML template's `<head>`:

```html
<script>
    (function () {
        var theme = localStorage.getItem('polypanel.theme');
        if (theme === 'dark' || (theme !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches)) {
            document.documentElement.classList.add('dark');
        }
    })();
</script>
```

## Components for your own pages

| Export | |
| --- | --- |
| `Layout` | The panel's layout: sidebar, top bar, title, breadcrumbs, header actions |
| `Icon` | A Heroicons outline icon by name |
| `Chart` | A chart from a chart widget's props |
| `ThemeMenu`, `useTheme`, `applyTheme` | The theme menu, and the theme as state |
| `useT`, `translate`, `useLanguage`, `Emphasis` | Translations (below) |
| `registerWidget` | A React component for a [custom dashboard widget](dashboard.md#custom-widgets) |
| `PanelProps`, `ChartWidget`, … | Types for the props PolyPanel sends |

## Translations

`useT()` translates a string with the panel's translations for the current language, replacing
`:name` placeholders:

```tsx
const t = useT();
t('Delete selected (:count)', { count: 3 });
```

`useLanguage()` gives the language's code, its direction (`ltr` or `rtl`), and the languages
users can switch to. Use logical Tailwind classes (`ms-2`, `pe-4`, `text-start`, `start-0`) so
your pages mirror in right-to-left languages, as PolyPanel's own do.
