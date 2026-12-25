import { LAYOUT_KINDS } from './linter';
import type { Column, Field, FieldPermissions, Filter } from './types';

const LAYOUT_KIND_SET = new Set<string>(LAYOUT_KINDS);

function hasRoleIntersection(allowed: readonly string[], viewerRoles: readonly string[]): boolean {
    if (allowed.length === 0) {
        return false;
    }
    const roleSet = new Set(viewerRoles);
    return allowed.some((role) => roleSet.has(role));
}

/**
 * Check whether a viewer with `roles` may view `field`.
 * Omitting `permissions.view` grants view access to all authenticated viewers.
 */
export function canViewField(field: { permissions?: FieldPermissions | null }, roles: readonly string[]): boolean {
    const viewRoles = field.permissions?.view;
    if (!Array.isArray(viewRoles)) {
        return true;
    }
    return hasRoleIntersection(viewRoles, roles);
}

/**
 * Check whether a viewer with `roles` may edit `field`.
 * Viewers who cannot view a field can never edit it.
 * Omitting `permissions.edit` allows editing by anyone who can view the field.
 */
export function canEditField(field: { permissions?: FieldPermissions | null }, roles: readonly string[]): boolean {
    if (!canViewField(field, roles)) {
        return false;
    }
    const editRoles = field.permissions?.edit;
    if (!Array.isArray(editRoles)) {
        return true;
    }
    return hasRoleIntersection(editRoles, roles);
}

/**
 * Filter a form's field tree for `roles`:
 * - Fields the viewer cannot view are removed.
 * - Fields the viewer can view but cannot edit are marked `readOnly: true`.
 */
export function filterFieldsForRoles(fields: readonly Field[], roles: readonly string[]): Field[] {
    const out: Field[] = [];

    for (const field of fields) {
        if (!canViewField(field, roles)) {
            continue;
        }

        if (LAYOUT_KIND_SET.has(field.kind)) {
            const nextSchema = Array.isArray(field.schema) ? filterFieldsForRoles(field.schema, roles) : field.schema;
            out.push({
                ...field,
                ...(nextSchema !== undefined ? { schema: nextSchema } : {}),
            });
            continue;
        }

        if (!canEditField(field, roles)) {
            out.push({
                ...field,
                readOnly: true,
            });
        } else {
            out.push({ ...field });
        }
    }

    return out;
}

function collectLeafPermissionMap(fields: readonly Field[], map: Map<string, Field>): void {
    for (const field of fields) {
        if (LAYOUT_KIND_SET.has(field.kind)) {
            if (Array.isArray(field.schema)) {
                collectLeafPermissionMap(field.schema, map);
            }
            continue;
        }
        if (field.name) {
            map.set(field.name, field);
        }
    }
}

/**
 * Filter table columns and filters by the view permissions of corresponding form fields.
 */
export function filterTableForRoles<T extends { columns: Column[]; filters?: Filter[] }>(
    table: T,
    formFields: readonly Field[],
    roles: readonly string[],
): T {
    const byName = new Map<string, Field>();
    collectLeafPermissionMap(formFields, byName);

    const columns = table.columns.filter((col) => {
        const field = byName.get(col.name);
        return field ? canViewField(field, roles) : true;
    });

    const filters = Array.isArray(table.filters)
        ? table.filters.filter((flt) => {
              const target = flt.column || flt.name;
              const field = byName.get(target);
              return field ? canViewField(field, roles) : true;
          })
        : table.filters;

    return {
        ...table,
        columns,
        ...(filters !== undefined ? { filters } : {}),
    };
}

/**
 * Redact keys from a record payload that the viewer's `roles` are not permitted to view.
 */
export function redactRecordForRoles<T extends Record<string, unknown>>(
    fields: readonly Field[],
    record: T,
    roles: readonly string[],
): Partial<T> {
    const byName = new Map<string, Field>();
    collectLeafPermissionMap(fields, byName);

    const clone: Record<string, unknown> = { ...record };
    for (const [name, field] of byName.entries()) {
        if (!canViewField(field, roles) && name in clone) {
            delete clone[name];
        }
    }
    return clone as Partial<T>;
}
