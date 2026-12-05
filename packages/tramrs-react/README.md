# @tramrs/react

The React and Inertia pages of [Tram](https://github.com/tramrs/tramrs), Filament-style admin
panels for Laravel for Rust.

> This repository is a read-only copy of `packages/tramrs-react` in
> [tramrs/tramrs](https://github.com/tramrs/tramrs), updated on every push. Please open issues and
> pull requests there.

## Install

```sh
npm install github:tramrs/react
```

Then import the theme and let Tailwind scan the package in `resources/css/app.css`:

```css
@import 'tailwindcss';
@import '@tramrs/react/theme.css';

@source '../../node_modules/@tramrs/react/src';
```

The package ships its TypeScript sources, so your Vite build compiles them. It needs `react`,
`react-dom`, and `@inertiajs/react` as peers. See the
[getting started guide](https://github.com/tramrs/tramrs/blob/HEAD/docs/getting-started.md) for the
Rust side.

## License

MIT
