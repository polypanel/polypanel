# PolyPanel Project DNA

> **North Star:** PolyPanel is the **modern, polyglot alternative to FilamentPHP** — delivering Filament-grade developer experience across **Laravel PHP**, **Laravel Rust**, and future **Go**, rendered by a single **Inertia + React (and later Vue)** frontend over one declarative JSON protocol, with **Hybrid Code-First + Dynamic Modules (Visual Builder → AI Co-Pilot → Eject to Code)** and **First-Class Arabic & RTL** built into the core.

This document is the architectural and product constitution of the PolyPanel repository. Every RFC, pull request, backend implementation, UI component, and AI-assisted change must respect these invariants.

---

## 1. Core Identity & Positioning

PolyPanel is **not** merely a port of Filament for languages without PHP. It is a direct, modern alternative to **FilamentPHP** designed for teams that want Filament's expressive server-side API without Livewire/Blade lock-in:

| Dimension | FilamentPHP | PolyPanel |
| :--- | :--- | :--- |
| **Rendering Layer** | Livewire + Blade + Alpine.js (PHP-only) | **Inertia.js + React 19 + Tailwind** (`@polypanel/vue` planned) — modern SPA UX and JS ecosystem |
| **Backend Languages** | PHP only | **Laravel PHP (`polypanel/laravel`)** and **Laravel Rust (`polypanel`)** as Tier-1 backends, plus future **Go** — sharing one JSON contract |
| **Module Authoring** | Code-First only | **Hybrid:** Code-First `Resource`s + zero-migration **Dynamic Modules** (`SchemaEngine` + Visual Builder + AI Co-Pilot) + **`polypanel:eject`** back to native code |
| **Arabic & RTL** | Addressed via overrides and varies across plugins | **RTL-Native from day one:** logical CSS (`start`/`end`), mirrored charts, and built-in Arabic localization on every component |

---

## 2. The 7 Non-Negotiable Genes (Invariants)

### Gene 1 — Protocol-First, Thin Backends (`Canonical JSON Protocol`)
- [`docs/protocol.md`](docs/protocol.md) is the single source of truth between backends and frontends.
- Frontends (`@polypanel/react`, future `@polypanel/vue`) never know which language served the request; backends never emit JSX or hand-crafted UI markup.
- **Laravel PHP** and **Laravel Rust** are both Tier-1 backends. Features belong in the shared protocol first and must converge toward full parity backed by conformance tests.

### Gene 2 — Hybrid by Nature, Zero Lock-in (`Code ↔ Dynamic ↔ Eject`)
- Traditional code-defined `Resource` classes and dynamic `SchemaEngine` modules live side by side in the same `Panel` and navigation sidebar.
- Traditional `Resource` classes always take precedence over dynamic slugs.
- Every dynamic module must remain ejectable to clean native code (`polypanel:eject`) with optional data migration so teams never face No-Code/Low-Code lock-in.

### Gene 3 — Declarative & Server-Authoritative Security
- Schemas are **strictly declarative JSON** — never executable code. Forbidden patterns (`<script`, `javascript:`, `eval(`, `new Function(`) are rejected at compile and registration time by `SchemaLinter`.
- Backends are the sole authority for validation, normalization, authorization, and unknown-field stripping. They always validate against the stored `schema_json` (`schema_key` + `schema_version`) and never trust client-submitted schema payloads.
- All multi-table persistence mutations (such as writing `dynamic_records` + `dynamic_record_indexes`) must execute atomically inside database transactions.

### Gene 4 — Filament-Grade Developer Experience
- Every API must feel immediately familiar to a Filament developer (`::make()`, fluent chainable builders, sensible defaults, zero-boilerplate CRUD) while remaining idiomatic in each host language (Idiomatic PHP in `backends/laravel-php`, Idiomatic Rust in `backends/laravel-rust`).

### Gene 5 — Arabic & RTL as a First-Class Citizen
- Right-to-left support is never an afterthought. Every page, table, form input, modal, chart, and Visual Builder screen must use logical CSS properties (`ms-*`, `me-*`, `ps-*`, `pe-*`, `start-*`, `end-*`, `text-start`) and be verified in Arabic (`dir="rtl"`) and dark mode before shipping.

### Gene 6 — Deterministic Builder First, Constrained AI Co-Pilot
- The **Visual Module Builder** comes first and works deterministically without any LLM.
- AI integrates strictly as a **Co-Pilot** inside the Builder: it outputs `Draft` schemas or incremental `AI Patch` operations (`source = "ai"`, `status = "draft"`), passes through a self-healing `SchemaLinter` loop, and requires explicit human preview and publish (`Human-in-the-Loop`).
- `polypanel:compile` updates `source = "code"` schemas and never overwrites `source = "builder"` or `source = "ai"` schemas unless `--force` is explicitly passed.

### Gene 7 — Disciplined Scope & Automated Quality Gates
- Keep modules focused and well-factored; avoid letting single files grow into untestable monoliths.
- Protect every invariant with automated tests across Rust (`cargo test` + `clippy -D warnings`), PHP (`phpunit`), and Frontend (`tsc`, build, and UI tests).
- Defer secondary expansions (such as Go backend, Vue frontend, and external showcase products like PolyCloud) until the current milestone's core quality gates are green.

---

## 3. Anti-Goals (What PolyPanel Refuses to Be)

- **Not a public marketing/blog CMS:** PolyPanel is built for admin panels, back-offices, ERPs, SaaS dashboards, and internal business applications.
- **Not a closed No-Code sandbox:** Developers must always be able to drop into code, extend with plugins, or eject dynamic modules to standard SQL tables and `Resource` classes.
- **Not tied to Livewire or a single backend language:** Every architectural decision preserves the clean Inertia + JSON boundary.
- **Not AI-first hype over reliability:** AI never bypasses `SchemaLinter`, never writes directly to production, and never replaces deterministic schema validation.

---

## 4. The 5-Question Gate (Before Merging Any Feature)

Before implementing or merging a feature, verify all five questions:

1. **Protocol:** Is the JSON shape clearly specified in [`docs/protocol.md`](docs/protocol.md) without leaking backend-specific assumptions?
2. **Parity:** Does this move `laravel-php` and `laravel-rust` closer to parity (or explicitly document any remaining backend follow-up)?
3. **Security:** Are all rules enforced server-side, free of executable schema strings, and safe against unknown/mass-assigned input?
4. **RTL & Theme:** Does the UI work cleanly in Arabic (`dir="rtl"`) and dark mode using logical CSS?
5. **Verification:** Is the behavior covered by automated tests and passing CI (`fmt`, `clippy`, `cargo test`, `phpunit`, frontend checks)?
