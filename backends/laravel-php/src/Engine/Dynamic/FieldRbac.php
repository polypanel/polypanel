<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Dynamic;

use PolyPanel\Engine\SchemaRecord;

/**
 * Server-side Field-Level RBAC evaluator enforcing `field.permissions.view` and
 * `field.permissions.edit` across forms, tables, infolists, record payloads,
 * writes, and revision audit trails (parity with `@polypanel/core` & Rust `FieldRbac`).
 */
final class FieldRbac
{
    private const LAYOUT_KINDS = [
        'section', 'grid', 'flex', 'fieldset', 'tabs', 'tab', 'wizard', 'step',
    ];

    /**
     * @param  array<string, mixed>  $field
     * @param  array<int, string>  $roles
     */
    public static function canView(array $field, array $roles): bool
    {
        $viewRoles = $field['permissions']['view'] ?? null;
        if (! is_array($viewRoles)) {
            return true;
        }

        if ($viewRoles === []) {
            return false;
        }

        return array_intersect($viewRoles, $roles) !== [];
    }

    /**
     * @param  array<string, mixed>  $field
     * @param  array<int, string>  $roles
     */
    public static function canEdit(array $field, array $roles): bool
    {
        if (! self::canView($field, $roles)) {
            return false;
        }

        $editRoles = $field['permissions']['edit'] ?? null;
        if (! is_array($editRoles)) {
            return true;
        }

        if ($editRoles === []) {
            return false;
        }

        return array_intersect($editRoles, $roles) !== [];
    }

    /**
     * @param  array<string, mixed>  $node
     */
    public static function isLayout(array $node): bool
    {
        return in_array($node['kind'] ?? '', self::LAYOUT_KINDS, true);
    }

    /**
     * Filter a form schema (`['columns' => ..., 'fields' => [...]]`) for `$roles`:
     * - Fields the viewer cannot view are stripped.
     * - Fields the viewer can view but cannot edit are marked `readOnly: true`.
     *
     * @param  array<string, mixed>  $form
     * @param  array<int, string>  $roles
     * @return array<string, mixed>
     */
    public static function filterForm(array $form, array $roles): array
    {
        $fields = is_array($form['fields'] ?? null) ? $form['fields'] : [];
        $form['fields'] = self::filterFields($fields, $roles);

        return $form;
    }

    /**
     * Filter an infolist schema (`['columns' => ..., 'fields' => [...]]`) for `$roles`.
     *
     * @param  array<string, mixed>  $infolist
     * @param  array<string, mixed>  $rawSchema
     * @param  array<int, string>  $roles
     * @return array<string, mixed>
     */
    public static function filterInfolist(array $infolist, array $rawSchema, array $roles): array
    {
        $leafMap = self::leafPermissionMap($rawSchema);
        $filterNodes = function (array $nodes) use (&$filterNodes, $leafMap, $roles): array {
            $out = [];
            foreach ($nodes as $node) {
                if (! is_array($node)) {
                    continue;
                }
                if (! self::canView($node, $roles)) {
                    continue;
                }
                $kind = (string) ($node['kind'] ?? '');
                if (in_array($kind, self::LAYOUT_KINDS, true)) {
                    if (isset($node['schema']) && is_array($node['schema'])) {
                        $node['schema'] = $filterNodes($node['schema']);
                    }
                    $out[] = $node;

                    continue;
                }
                $name = (string) ($node['name'] ?? '');
                if ($name !== '' && isset($leafMap[$name]) && ! self::canView($leafMap[$name], $roles)) {
                    continue;
                }
                $out[] = $node;
            }

            return $out;
        };

        $infolist['fields'] = $filterNodes(is_array($infolist['fields'] ?? null) ? $infolist['fields'] : []);

        return $infolist;
    }

    /**
     * Filter table columns and filters by the view permissions of corresponding form fields.
     *
     * @param  array<string, mixed>  $table
     * @param  array<string, mixed>  $rawSchema
     * @param  array<int, string>  $roles
     * @return array<string, mixed>
     */
    public static function filterTable(array $table, array $rawSchema, array $roles): array
    {
        $leafMap = self::leafPermissionMap($rawSchema);

        $columns = [];
        foreach (($table['columns'] ?? []) as $col) {
            if (! is_array($col)) {
                continue;
            }
            $name = (string) ($col['name'] ?? '');
            if ($name !== '' && isset($leafMap[$name]) && ! self::canView($leafMap[$name], $roles)) {
                continue;
            }
            $columns[] = $col;
        }
        $table['columns'] = $columns;

        if (isset($table['filters']) && is_array($table['filters'])) {
            $filters = [];
            foreach ($table['filters'] as $flt) {
                if (! is_array($flt)) {
                    continue;
                }
                $target = (string) ($flt['column'] ?? $flt['name'] ?? '');
                if ($target !== '' && isset($leafMap[$target]) && ! self::canView($leafMap[$target], $roles)) {
                    continue;
                }
                $filters[] = $flt;
            }
            $table['filters'] = $filters;
        }

        return $table;
    }

    /**
     * Strip any unviewable field keys from a single hydrated record or payload.
     *
     * @param  array<string, mixed>  $rawSchema
     * @param  array<string, mixed>  $record
     * @param  array<int, string>  $roles
     * @return array<string, mixed>
     */
    public static function redactRecord(array $rawSchema, array $record, array $roles): array
    {
        foreach (self::leafPermissionMap($rawSchema) as $name => $field) {
            if (! self::canView($field, $roles)) {
                unset($record[$name]);
            }
        }

        return $record;
    }

    /**
     * Build a read-adapted `SchemaRecord` whose table only has the columns and filters `$roles` may
     * view, so a query can't search, sort, or filter by a hidden field.
     *
     * @param  array<int, string>  $roles
     */
    public static function schemaForRead(SchemaRecord $schema, array $roles): SchemaRecord
    {
        $raw = $schema->schema;
        if (is_array($raw['table'] ?? null)) {
            $raw['table'] = self::filterTable($raw['table'], $raw, $roles);
        }

        return new SchemaRecord(
            key: $schema->key,
            version: $schema->version,
            hash: $schema->hash,
            source: $schema->source,
            status: $schema->status,
            schema: $raw,
        );
    }

    /**
     * Build a write-adapted `SchemaRecord` where fields not editable by `$roles`
     * are marked `readOnly: true` (so `SchemaValidatorNormalizer` skips them and
     * rejects tampering attempts without throwing required-field errors).
     *
     * @param  array<int, string>  $roles
     */
    public static function schemaForWrite(SchemaRecord $schema, array $roles): SchemaRecord
    {
        $raw = $schema->schema;
        if (isset($raw['form']['fields']) && is_array($raw['form']['fields'])) {
            $raw['form']['fields'] = self::markUneditableFieldsReadOnly($raw['form']['fields'], $roles);
        }

        return new SchemaRecord(
            key: $schema->key,
            version: $schema->version,
            hash: $schema->hash,
            source: $schema->source,
            status: $schema->status,
            schema: $raw,
        );
    }

    /**
     * Preserve existing values (on update) or schema defaults (on create) for fields
     * that `$roles` are not permitted to edit.
     *
     * @param  array<string, mixed>  $rawSchema
     * @param  array<string, mixed>  $normalizedPayload
     * @param  array<string, mixed>|null  $existingPayload
     * @param  array<int, string>  $roles
     * @return array<string, mixed>
     */
    public static function mergeProtectedValues(
        array $rawSchema,
        array $normalizedPayload,
        ?array $existingPayload,
        array $roles,
    ): array {
        foreach (self::leafPermissionMap($rawSchema) as $name => $field) {
            if (self::canEdit($field, $roles)) {
                continue;
            }
            unset($normalizedPayload[$name]);
            if ($existingPayload !== null && array_key_exists($name, $existingPayload)) {
                $normalizedPayload[$name] = $existingPayload[$name];
            } elseif ($existingPayload === null && array_key_exists('default', $field)) {
                $normalizedPayload[$name] = $field['default'];
            }
        }

        return $normalizedPayload;
    }

    /**
     * Redact revision entries for `$roles`, removing unviewable fields from
     * `before_payload`, `after_payload`, and `changed_fields`.
     *
     * @param  array<string, mixed>  $rawSchema
     * @param  array<int, array<string, mixed>>  $revisions
     * @param  array<int, string>  $roles
     * @return array<int, array<string, mixed>>
     */
    public static function redactRevisions(array $rawSchema, array $revisions, array $roles): array
    {
        $leafMap = self::leafPermissionMap($rawSchema);
        $hidden = [];
        foreach ($leafMap as $name => $field) {
            if (! self::canView($field, $roles)) {
                $hidden[$name] = true;
            }
        }

        if ($hidden === []) {
            return $revisions;
        }

        // Older revisions hold hidden fields under the names they had before they were renamed.
        $rules = is_array($rawSchema['upcast'] ?? null) ? $rawSchema['upcast'] : [];
        usort($rules, static fn (mixed $a, mixed $b): int => ((int) ($b['from_version'] ?? 0)) <=> ((int) ($a['from_version'] ?? 0)));
        foreach ($rules as $rule) {
            foreach (['copy', 'rename'] as $kind) {
                foreach (is_array($rule[$kind] ?? null) ? $rule[$kind] : [] as $oldName => $newName) {
                    if (is_string($newName) && isset($hidden[$newName]) && ! isset($leafMap[$oldName])) {
                        $hidden[$oldName] = true;
                    }
                }
            }
        }

        $out = [];
        foreach ($revisions as $rev) {
            if (is_array($rev['before_payload'] ?? null)) {
                foreach (array_keys($hidden) as $k) {
                    unset($rev['before_payload'][$k]);
                }
            }
            if (is_array($rev['after_payload'] ?? null)) {
                foreach (array_keys($hidden) as $k) {
                    unset($rev['after_payload'][$k]);
                }
            }
            if (is_array($rev['changed_fields'] ?? null)) {
                $rev['changed_fields'] = array_values(array_filter(
                    $rev['changed_fields'],
                    static fn (mixed $f): bool => ! is_string($f) || ! isset($hidden[$f]),
                ));
            }
            $out[] = $rev;
        }

        return $out;
    }

    /**
     * @param  array<int, mixed>  $fields
     * @param  array<int, string>  $roles
     * @return array<int, array<string, mixed>>
     */
    private static function filterFields(array $fields, array $roles): array
    {
        $out = [];
        foreach ($fields as $field) {
            if (! is_array($field) || ! self::canView($field, $roles)) {
                continue;
            }
            $kind = (string) ($field['kind'] ?? '');
            if (in_array($kind, self::LAYOUT_KINDS, true)) {
                if (isset($field['schema']) && is_array($field['schema'])) {
                    $field['schema'] = self::filterFields($field['schema'], $roles);
                }
                $out[] = $field;

                continue;
            }
            if (! self::canEdit($field, $roles)) {
                $field['readOnly'] = true;
            }
            $out[] = $field;
        }

        return $out;
    }

    /**
     * @param  array<int, mixed>  $fields
     * @param  array<int, string>  $roles
     * @return array<int, mixed>
     */
    private static function markUneditableFieldsReadOnly(array $fields, array $roles): array
    {
        $out = [];
        foreach ($fields as $field) {
            if (! is_array($field)) {
                continue;
            }
            $kind = (string) ($field['kind'] ?? '');
            if (in_array($kind, self::LAYOUT_KINDS, true)) {
                if (isset($field['schema']) && is_array($field['schema'])) {
                    $field['schema'] = self::markUneditableFieldsReadOnly($field['schema'], $roles);
                }
                $out[] = $field;

                continue;
            }
            if (! self::canEdit($field, $roles)) {
                $field['readOnly'] = true;
                $field['required'] = false;
            }
            $out[] = $field;
        }

        return $out;
    }

    /**
     * @param  array<string, mixed>  $rawSchema
     * @return array<string, array<string, mixed>>
     */
    public static function leafPermissionMap(array $rawSchema): array
    {
        $map = [];
        $collect = function (array $fields) use (&$collect, &$map): void {
            foreach ($fields as $field) {
                if (! is_array($field)) {
                    continue;
                }
                $kind = (string) ($field['kind'] ?? '');
                if (in_array($kind, self::LAYOUT_KINDS, true)) {
                    if (isset($field['schema']) && is_array($field['schema'])) {
                        $collect($field['schema']);
                    }

                    continue;
                }
                $name = trim((string) ($field['name'] ?? ''));
                if ($name !== '') {
                    $map[$name] = $field;
                }
            }
        };

        $fields = is_array($rawSchema['form']['fields'] ?? null) ? $rawSchema['form']['fields'] : [];
        $collect($fields);

        return $map;
    }
}
