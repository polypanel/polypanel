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

    public function apply(string $key, array $schema): array
    {
        $errors = [];

        $this->scanForUnsafeStrings($schema, '$', $errors);

        if (isset($schema['form']) && is_array($schema['form']) && isset($schema['form']['fields']) && is_array($schema['form']['fields'])) {
            $leafNames = [];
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
