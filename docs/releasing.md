# Releasing

PolyPanel is two packages released together, with the same version number:

- `polypanel` on crates.io, from `crates/polypanel` (code imports it as `polypanel`);
- `@polypanel/react` on npm, from `packages/polypanel-react`.

Versions follow [Semantic Versioning](https://semver.org). Before 1.0, a new minor version (0.2,
0.3) may break the API, and a patch version (0.1.1) only fixes bugs. Every change worth knowing
goes into [CHANGELOG.md](https://github.com/polypanel/polypanel/blob/main/CHANGELOG.md) under
"Unreleased" as it lands.

## Before the first release

These are set once, by a maintainer with access to the accounts:

1. Own the `polypanel` crate on crates.io, and the `@polypanel` scope on npm.
2. Turn on GitHub Pages for this repository, with "GitHub Actions" as its source, for the
   [documentation site](#the-documentation-site).
3. Give the `SPLIT_TOKEN` secret push access to `polypanel/rust` and `polypanel/react`.

## Cutting a release

1. Pick the version, say `0.2.0`, and set it in both packages:
    - `version` in `crates/polypanel/Cargo.toml`;
    - `version` in `packages/polypanel-react/package.json`.
2. Run `cargo build` and `npm install` so `Cargo.lock` and `package-lock.json` pick it up.
3. In `CHANGELOG.md`, rename "Unreleased" to the version and the date, as
   `## [0.2.0] - 2027-01-15`, start a new empty "Unreleased" section above it, and update the
   links at the bottom.
4. Check that everything CI checks passes, then check what each package will contain:

   ```sh
   cargo package -p polypanel --features sqlite --list
   cargo publish -p polypanel --features sqlite --dry-run
   (cd packages/polypanel-react && npm pack --dry-run)
   ```

   The crate needs a database driver feature to build on its own; docs.rs builds it with
   `sqlite`, as `[package.metadata.docs.rs]` says.
5. Commit as "Release 0.2.0", merge it to `main`, and tag the merge commit:

   ```sh
   git tag -a v0.2.0 -m "PolyPanel 0.2.0"
   git push origin v0.2.0
   ```

   The tag runs the split workflow, which copies each package to its read-only repository with
   the tag, and the docs workflow, which deploys the documentation site.
6. Publish both packages, from the tagged commit:

   ```sh
   cargo publish -p polypanel --features sqlite
   (cd packages/polypanel-react && npm publish)
   ```

   `publishConfig` in `package.json` publishes the scoped package as public.
7. Make a GitHub release from the tag, with that version's section of the changelog as its notes.

A version on crates.io or npm can't be replaced: if something is wrong, release a patch version.
Yank it with `cargo yank --version 0.2.0 polypanel` or `npm deprecate @polypanel/react@0.2.0 "…"` only
when it would harm people who install it.

## The documentation site

The site, at [polypanel.github.io](https://polypanel.github.io), has its own repository:
[polypanel/polypanel.github.io](https://github.com/polypanel/polypanel.github.io), built with
[Astro](https://astro.build/) and [Starlight](https://starlight.astro.build/). Its documentation
pages are these files, which it copies in before each build, so a docs page is changed here, in the
same pull request as the code it describes. A new page also needs a place in the sidebar, in the
site's `astro.config.mjs`; the landing pages are kept there too. To preview the site, clone it next
to this repository:

```sh
git clone https://github.com/polypanel/polypanel.github.io.git ../polypanel.github.io
cd ../polypanel.github.io
npm install
npm run dev
```

The docs workflow builds the site with a pull request's pages, so broken links fail it, and asks the
site to deploy again when the docs change on `main`.

## Translations

PolyPanel ships its own text in English, Arabic, French, and Spanish. A new language is a new table in
`crates/polypanel/src/i18n/`, with every English text of the Arabic table in the same order, and an
entry in `BUILT_IN` and `built_in` in `crates/polypanel/src/i18n.rs`; the
`built_in_languages_are_complete` test checks that no text is missing. When PolyPanel gains new text,
add it to every table.
