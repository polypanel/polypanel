# Roadmap for PHP

`polypanel/laravel` is at version 0.1 and isn't on Packagist yet. This page lists what works today and
what comes next. The plan for the whole project, Rust included, is in the
[Master Plan](../PLAN.md).

## Done

| Area | What works |
| --- | --- |
| Panels | several panels, branding, login, registration, profile, access rules, languages with right-to-left |
| [Resources](resources.md) | list, create, edit, and view pages, authorization, hooks, soft deletes, relation managers, global search |
| [Forms](forms.md) | all fields and layouts, relationships, uploads, repeaters, conditions, field permissions |
| [Tables](tables.md) | columns, inline editing, filters, search, sorting, CSV export |
| [Actions](actions.md) | record, bulk, and header actions, modal forms, copying a record |
| [Dashboard](dashboard.md) | stats, six kinds of charts, table widgets |
| [Tenancy](tenancy.md) | one database for all tenants, or one each |
| [Schema engine](modules.md) | compiled schemas, dynamic modules, the visual builder, computed fields, workflows, relationships between modules, versions, revisions, and eject to code |

## Next

| Item | Scope |
| --- | --- |
| Release | publish `polypanel/laravel` on Packagist, and `@polypanel/core` and `@polypanel/react` on npm |
| Tenant scoping | keep built-in widgets and relationship filters to the current tenant |
| Server checks | accepted file types of uploads, and the rules of fields inside repeaters and builders |
| Imports and queued exports | CSV files read and written in queued jobs |
| Notifications | database notifications under a bell |
| Account security | password reset, email verification, and multi-factor authentication |
| Revisions page | a record's history in the panel, not only as JSON |
| AI modules | a contract for generating modules, and small patches to existing ones |
