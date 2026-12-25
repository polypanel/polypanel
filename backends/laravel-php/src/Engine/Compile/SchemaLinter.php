<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Compile;

/**
 * Built-in `SchemaFilter` that enforces PolyPanel's declarative schema invariants:
 * - Only allowed field kinds and column formats.
 * - Non-empty, unique leaf field names within a form.
 * - Valid `visibleWhen.field` references.
 * - No executable code strings (`<script`, `javascript:`, `eval(`, `function(`).
 */
class SchemaLinter implements SchemaFilter
{
    private const ALLOWED_FIELD_KINDS = [
        'text', 'email', 'password', 'number', 'textarea', 'select', 'toggle', 'checkbox',
        'radio', 'checkbox_list', 'date', 'date_time', 'time', 'tags_input', 'key_value',
        'color_picker', 'markdown_editor', 'rich_editor', 'repeater', 'builder', 'file_upload',
        'slider', 'toggle_buttons', 'code_editor', 'one_time_code', 'morph_to_select',
        'hidden', 'placeholder', 'entry', 'custom',
        'callout', 'text_block', 'html', 'image', 'empty_state', 'relation_table',
        'section', 'grid', 'flex', 'fieldset', 'tabs', 'tab', 'wizard', 'step',
    ];

    private const LAYOUT_KINDS = [
        'section', 'grid', 'flex', 'fieldset', 'tabs', 'tab', 'wizard', 'step',
    ];

    private const ALLOWED_COLUMN_FORMATS = [
        'text', 'boolean', 'badge', 'date', 'date_time', 'money', 'number', 'image',
        'custom', 'toggle', 'checkbox', 'color', 'select', 'text_input',
    ];

    private const FORBIDDEN_PATTERNS = [
        '/<script\b/i',
        '/javascript\s*:/i',
        '/\beval\s*\(/i',
        '/\bnew\s+Function\s*\(/i',
    ];

    private const ALLOWED_EXPRESSION_OPS = [
        'literal', 'field', 'add', 'sub', 'mul', 'div', 'round', 'min', 'max',
        'concat', 'eq', 'neq', 'gt', 'gte', 'lt', 'lte', 'and', 'or', 'not', 'if', 'coalesce',
    ];

    private const SQL_IDENTIFIER_PATTERN = '/^[a-zA-Z_][a-zA-Z0-9_]*$/';

    public function apply(string $key, array $schema): array
    {
        $errors = [];

        $this->scanForUnsafeStrings($schema, '$', $errors);

        $leafNames = [];
        $hasFormFields = isset($schema['form']) && is_array($schema['form']) && isset($schema['form']['fields']) && is_array($schema['form']['fields']);
        if ($hasFormFields) {
            $conditions = [];
            $this->lintFields($schema['form']['fields'], 'form.fields', $leafNames, $conditions, $errors);

            foreach ($conditions as [$path, $targetField]) {
                if (! isset($leafNames[$targetField])) {
                    $errors[] = "{$path}.visibleWhen.field references unknown field [{$targetField}].";
                }
            }
        }

        if (isset($schema['table']) && is_array($schema['table']) && isset($schema['table']['columns']) && is_array($schema['table']['columns'])) {
            foreach ($schema['table']['columns'] as $index => $column) {
                if (! is_array($column)) {
                    $errors[] = "table.columns[{$index}] must be an object.";

                    continue;
                }
                $name = $column['name'] ?? null;
                if (! is_string($name) || trim($name) === '') {
                    $errors[] = "table.columns[{$index}].name must be a non-empty string.";
                }
                $formatType = is_array($column['format'] ?? null) ? ($column['format']['type'] ?? null) : null;
                if (! is_string($formatType) || ! in_array($formatType, self::ALLOWED_COLUMN_FORMATS, true)) {
                    $errors[] = "table.columns[{$index}].format.type has unsupported format [".(string) $formatType.'].';
                }
            }
        }

        if (array_key_exists('workflows', $schema) && $schema['workflows'] !== null) {
            $this->lintWorkflows($schema['workflows'], $hasFormFields, $leafNames, $errors);
        }

        if (array_key_exists('upcast', $schema) && $schema['upcast'] !== null) {
            $this->lintUpcast($schema['upcast'], $errors);
        }

        if ($errors !== []) {
            throw new SchemaLintException($key, $errors);
        }

        return $schema;
    }

    /**
     * @param  array<int, mixed>  $fields
     * @param  array<string, true>  $leafNames
     * @param  array<int, array{0: string, 1: string}>  $conditions
     * @param  array<int, string>  $errors
     */
    private function lintFields(array $fields, string $basePath, array &$leafNames, array &$conditions, array &$errors): void
    {
        foreach ($fields as $index => $field) {
            $path = "{$basePath}[{$index}]";
            if (! is_array($field)) {
                $errors[] = "{$path} must be an object.";

                continue;
            }

            $kind = $field['kind'] ?? null;
            if (! is_string($kind) || ! in_array($kind, self::ALLOWED_FIELD_KINDS, true)) {
                $errors[] = "{$path}.kind has unsupported field kind [".(string) $kind.'].';

                continue;
            }

            if (array_key_exists('permissions', $field) && $field['permissions'] !== null) {
                $this->lintPermissions($field['permissions'], "{$path}.permissions", $errors);
            }

            if (in_array($kind, self::LAYOUT_KINDS, true)) {
                if (isset($field['schema']) && is_array($field['schema'])) {
                    $this->lintFields($field['schema'], "{$path}.schema", $leafNames, $conditions, $errors);
                }

                continue;
            }

            $name = $field['name'] ?? null;
            if (! is_string($name) || trim($name) === '') {
                $errors[] = "{$path}.name must be a non-empty string.";
            } elseif (isset($leafNames[$name])) {
                $errors[] = "{$path}.name duplicates existing field [{$name}].";
            } else {
                $leafNames[$name] = true;
            }

            if (isset($field['visibleWhen']) && is_array($field['visibleWhen'])) {
                $target = $field['visibleWhen']['field'] ?? null;
                if (! is_string($target) || trim($target) === '') {
                    $errors[] = "{$path}.visibleWhen.field must be a non-empty string.";
                } else {
                    $conditions[] = [$path, $target];
                }
            }

            if (array_key_exists('computed', $field) && $field['computed'] !== null) {
                $this->lintExpression($field['computed'], "{$path}.computed", $errors);
            }

            if (array_key_exists('relation', $field) && $field['relation'] !== null) {
                $this->lintRelation($field['relation'], "{$path}.relation", $errors);
            }
        }
    }

    /**
     * @param  array<int, string>  $errors
     */
    private function lintPermissions(mixed $permissions, string $path, array &$errors): void
    {
        if (! is_array($permissions) || ($permissions !== [] && array_is_list($permissions))) {
            $errors[] = "{$path} must be an object.";

            return;
        }

        foreach (array_keys($permissions) as $key) {
            if ($key !== 'view' && $key !== 'edit') {
                $errors[] = "{$path}.{$key} is not a supported permission scope (expected [view] or [edit]).";
            }
        }

        foreach (['view', 'edit'] as $scope) {
            if (! array_key_exists($scope, $permissions) || $permissions[$scope] === null) {
                continue;
            }
            $list = $permissions[$scope];
            if (! is_array($list) || ! array_is_list($list)) {
                $errors[] = "{$path}.{$scope} must be an array of non-empty role strings.";

                continue;
            }
            foreach ($list as $role) {
                if (! is_string($role) || trim($role) === '') {
                    $errors[] = "{$path}.{$scope} must be an array of non-empty role strings.";
                    break;
                }
            }
        }
    }

    /**
     * @param  array<int, string>  $errors
     */
    private function lintExpression(mixed $node, string $path, array &$errors, int $depth = 0): void
    {
        if ($depth > 32) {
            $errors[] = "{$path} exceeds maximum expression depth of 32.";

            return;
        }
        if (! is_array($node)) {
            $errors[] = "{$path} must be an expression object.";

            return;
        }
        $op = is_string($node['op'] ?? null) ? $node['op'] : '';
        if (! in_array($op, self::ALLOWED_EXPRESSION_OPS, true)) {
            $errors[] = "{$path}.op has unsupported expression operator [{$op}].";

            return;
        }
        if ($op === 'field') {
            $name = is_string($node['name'] ?? null) ? trim($node['name']) : '';
            if ($name === '') {
                $errors[] = "{$path}.name must be a non-empty string.";
            }
        }
        if (isset($node['args']) && is_array($node['args'])) {
            foreach ($node['args'] as $idx => $child) {
                $this->lintExpression($child, "{$path}.args[{$idx}]", $errors, $depth + 1);
            }
        }
        if ($op === 'if') {
            if (array_key_exists('cond', $node)) {
                $this->lintExpression($node['cond'], "{$path}.cond", $errors, $depth + 1);
            }
            if (array_key_exists('then', $node)) {
                $this->lintExpression($node['then'], "{$path}.then", $errors, $depth + 1);
            }
            if (array_key_exists('else', $node)) {
                $this->lintExpression($node['else'], "{$path}.else", $errors, $depth + 1);
            }
        }
    }

    /**
     * @param  array<int, string>  $errors
     */
    private function lintRelation(mixed $relation, string $path, array &$errors): void
    {
        if (! is_array($relation)) {
            $errors[] = "{$path} must be an object.";

            return;
        }
        $target = is_string($relation['target'] ?? null) ? $relation['target'] : '';
        if ($target === 'dynamic') {
            $schemaKey = is_string($relation['schema_key'] ?? null) ? trim($relation['schema_key']) : '';
            $titleField = is_string($relation['title_field'] ?? null) ? trim($relation['title_field']) : '';
            if ($schemaKey === '') {
                $errors[] = "{$path}.schema_key must be a non-empty string.";
            }
            if ($titleField === '') {
                $errors[] = "{$path}.title_field must be a non-empty string.";
            }
        } elseif ($target === 'table') {
            $table = is_string($relation['table'] ?? null) ? $relation['table'] : '';
            $titleColumn = is_string($relation['title_column'] ?? null) ? $relation['title_column'] : '';
            $valueColumn = is_string($relation['value_column'] ?? null) ? $relation['value_column'] : 'id';
            if (preg_match(self::SQL_IDENTIFIER_PATTERN, $table) !== 1) {
                $errors[] = "{$path}.table must be a valid SQL identifier.";
            }
            if (preg_match(self::SQL_IDENTIFIER_PATTERN, $titleColumn) !== 1) {
                $errors[] = "{$path}.title_column must be a valid SQL identifier.";
            }
            if (preg_match(self::SQL_IDENTIFIER_PATTERN, $valueColumn) !== 1) {
                $errors[] = "{$path}.value_column must be a valid SQL identifier.";
            }
        } else {
            $errors[] = "{$path}.target must be either [dynamic] or [table].";
        }
    }

    /**
     * @param  array<string, true>  $leafNames
     * @param  array<int, string>  $errors
     */
    private function lintWorkflows(mixed $workflow, bool $hasFormFields, array $leafNames, array &$errors): void
    {
        if (! is_array($workflow)) {
            $errors[] = 'workflows must be an object.';

            return;
        }
        $wfField = is_string($workflow['field'] ?? null) ? trim($workflow['field']) : '';
        if ($wfField === '') {
            $errors[] = 'workflows.field must be a non-empty string.';
        } elseif ($hasFormFields && ! isset($leafNames[$wfField])) {
            $errors[] = "workflows.field references unknown field [{$wfField}].";
        }
        $transitions = $workflow['transitions'] ?? null;
        if (! is_array($transitions) || $transitions === []) {
            $errors[] = 'workflows.transitions must be a non-empty array.';

            return;
        }
        foreach ($transitions as $idx => $tr) {
            if (! is_array($tr)) {
                $errors[] = "workflows.transitions[{$idx}] must be an object.";

                continue;
            }
            if (! is_string($tr['name'] ?? null) || trim($tr['name']) === '') {
                $errors[] = "workflows.transitions[{$idx}].name must be a non-empty string.";
            }
            if (! is_string($tr['to'] ?? null) || trim($tr['to']) === '') {
                $errors[] = "workflows.transitions[{$idx}].to must be a non-empty string.";
            }
            $from = $tr['from'] ?? null;
            if (! is_array($from) || $from === []) {
                $errors[] = "workflows.transitions[{$idx}].from must be a non-empty string array.";
            } else {
                foreach ($from as $state) {
                    if (! is_string($state) || trim($state) === '') {
                        $errors[] = "workflows.transitions[{$idx}].from must contain non-empty strings.";
                        break;
                    }
                }
            }
        }
    }

    /**
     * @param  array<int, string>  $errors
     */
    private function lintUpcast(mixed $upcast, array &$errors): void
    {
        if (! is_array($upcast)) {
            $errors[] = 'upcast must be an array.';

            return;
        }
        foreach ($upcast as $idx => $rule) {
            $ver = is_array($rule) ? ($rule['from_version'] ?? null) : null;
            if (! is_int($ver) || $ver < 1) {
                $errors[] = "upcast[{$idx}].from_version must be an integer >= 1.";
            }
        }
    }

    /**
     * @param  array<int, string>  $errors
     */
    private function scanForUnsafeStrings(mixed $value, string $path, array &$errors): void
    {
        if (is_string($value)) {
            foreach (self::FORBIDDEN_PATTERNS as $pattern) {
                if (preg_match($pattern, $value) === 1) {
                    $errors[] = "{$path} contains forbidden executable pattern.";
                    break;
                }
            }

            return;
        }

        if (is_array($value)) {
            foreach ($value as $k => $v) {
                $this->scanForUnsafeStrings($v, "{$path}.{$k}", $errors);
            }
        }
    }
}
