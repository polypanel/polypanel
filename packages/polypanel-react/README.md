# @polypanel/react

The React and Inertia pages of [PolyPanel](https://github.com/polypanel/polypanel), Filament-style admin
panels for Laravel for Rust.

> This repository is a read-only copy of `packages/polypanel-react` in
> [polypanel/polypanel](https://github.com/polypanel/polypanel), updated on every push. Please open issues and
> pull requests there.

## Install

```sh
npm install github:polypanel/react
```

Then import the theme and let Tailwind scan the package in `resources/css/app.css`:

```css
@import 'tailwindcss';
@import '@polypanel/react/theme.css';

@source '../../node_modules/@polypanel/react/src';
```

The package ships its TypeScript sources, so your Vite build compiles them. It needs `react`,
`react-dom`, and `@inertiajs/react` as peers. See the
[getting started guide](https://github.com/polypanel/polypanel/blob/HEAD/docs/getting-started.md) for the
Rust side.

## License

MIT
