<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

use Illuminate\Validation\Rule;
use PolyPanel\Engine\Dynamic\FieldRbac;
use PolyPanel\Support\Str;

/**
 * Base class for form fields and layout components.
 */
abstract class Field
{
    protected string $name;

    protected string $kind;

    protected string $label;

    protected bool $required = false;

    protected ?string $placeholder = null;

    protected ?string $helperText = null;

    protected int $columnSpan = 1;

    protected bool $disabled = false;

    protected bool $readOnly = false;

    protected bool $autofocus = false;

    protected ?string $hint = null;

    protected ?string $hintIcon = null;

    protected mixed $default = null;

    protected bool $hasDefault = false;

    /** @var array{field: string, values?: array<int, mixed>, filled: bool, negate: bool}|null */
    protected ?array $visibleWhen = null;

    /** @var array<int, mixed> */
    protected array $extraRules = [];

    protected bool $unique = false;

    protected ?string $uniqueColumn = null;

    /** @var array{view?: array<int, string>, edit?: array<int, string>}|null */
    protected ?array $permissions = null;

    public function __construct(string $name, string $kind)
    {
        $this->name = $name;
        $this->kind = $kind;
        $this->label = Str::headline($name);
    }

    public function getName(): string
    {
        return $this->name;
    }

    public function getKind(): string
    {
        return $this->kind;
    }

    public function getLabel(): string
    {
        return $this->label;
    }

    public function isLayout(): bool
    {
        return in_array($this->kind, ['section', 'grid', 'flex', 'fieldset', 'tabs', 'tab', 'wizard', 'step'], true);
    }

    /**
     * @return array<int, Field>
     */
    public function getChildFields(): array
    {
        return [];
    }

    public function label(string $label): static
    {
        $this->label = $label;

        return $this;
    }

    public function required(bool $required = true): static
    {
        $this->required = $required;

        return $this;
    }

    public function placeholder(string $placeholder): static
    {
        $this->placeholder = $placeholder;

        return $this;
    }

    public function helperText(string $helperText): static
    {
        $this->helperText = $helperText;

        return $this;
    }

    public function columnSpan(int $span): static
    {
        $this->columnSpan = max(1, $span);

        return $this;
    }

    public function columnSpanFull(): static
    {
        $this->columnSpan = 12;

        return $this;
    }

    public function disabled(bool $disabled = true): static
    {
        $this->disabled = $disabled;

        return $this;
    }

    public function isDisabled(): bool
    {
        return $this->disabled;
    }

    public function readOnly(bool $readOnly = true): static
    {
        $this->readOnly = $readOnly;

        return $this;
    }

    public function isReadOnly(): bool
    {
        return $this->readOnly;
    }

    public function autofocus(bool $autofocus = true): static
    {
        $this->autofocus = $autofocus;

        return $this;
    }

    public function hint(string $hint, ?string $icon = null): static
    {
        $this->hint = $hint;
        $this->hintIcon = $icon;

        return $this;
    }

    public function default(mixed $value): static
    {
        $this->default = $value;
        $this->hasDefault = true;

        return $this;
    }

    public function hasDefault(): bool
    {
        return $this->hasDefault;
    }

    public function getDefault(): mixed
    {
        if ($this->hasDefault) {
            return $this->default;
        }

        return match ($this->kind) {
            'toggle', 'checkbox' => false,
            default => '',
        };
    }

    public function visibleWhen(string $field, mixed $value, bool $negate = false): static
    {
        $this->visibleWhen = [
            'field' => $field,
            'values' => is_array($value) ? array_values($value) : [$value],
            'filled' => false,
            'negate' => $negate,
        ];

        return $this;
    }

    public function visibleWhenFilled(string $field, bool $negate = false): static
    {
        $this->visibleWhen = [
            'field' => $field,
            'filled' => true,
            'negate' => $negate,
        ];

        return $this;
    }

    /**
     * Evaluates whether this field is visible given the submitted payload.
     *
     * @param  array<string, mixed>  $data
     */
    public function isVisibleFor(array $data): bool
    {
        if ($this->visibleWhen === null) {
            return true;
        }

        $actual = $data[$this->visibleWhen['field']] ?? null;
        if ($this->visibleWhen['filled']) {
            $matches = $actual !== null && $actual !== '' && $actual !== [];
        } else {
            $values = $this->visibleWhen['values'] ?? [];
            $matches = false;
            foreach ($values as $expected) {
                if ((string) $actual === (string) $expected || $actual === $expected) {
                    $matches = true;
                    break;
                }
            }
        }

        return $this->visibleWhen['negate'] ? ! $matches : $matches;
    }

    public function unique(?string $column = null): static
    {
        $this->unique = true;
        $this->uniqueColumn = $column;

        return $this;
    }

    /**
     * @param  array<int, mixed>  $rules
     */
    public function rules(array $rules): static
    {
        $this->extraRules = array_merge($this->extraRules, $rules);

        return $this;
    }

    /**
     * Builds Laravel validation rules for this field.
     *
     * @return array<int, mixed>
     */
    public function buildValidationRules(string $table, string $primaryKey, mixed $ignoreId = null, bool $isUpdate = false): array
    {
        if ($this->disabled || $this->readOnly || $this->isLayout()) {
            return [];
        }

        $rules = [];

        if ($this->kind === 'password' && $isUpdate) {
            $rules[] = 'nullable';
        } elseif ($this->required) {
            $rules[] = 'required';
        } else {
            $rules[] = 'nullable';
        }

        $rules = array_merge($rules, $this->kindValidationRules());

        if ($this->unique) {
            $rule = Rule::unique($table, $this->uniqueColumn ?? $this->name);
            if ($ignoreId !== null) {
                $rule->ignore($ignoreId, $primaryKey);
            }
            $rules[] = $rule;
        }

        return array_merge($rules, $this->extraRules);
    }

    /**
     * @return array<int, mixed>
     */
    protected function kindValidationRules(): array
    {
        return [];
    }

    /**
     * @param  array<int, string>|null  $view
     * @param  array<int, string>|null  $edit
     */
    public function permissions(?array $view = null, ?array $edit = null): static
    {
        $perms = [];
        if ($view !== null) {
            $perms['view'] = array_values($view);
        }
        if ($edit !== null) {
            $perms['edit'] = array_values($edit);
        }
        $this->permissions = $perms !== [] ? $perms : null;

        return $this;
    }

    /**
     * @param  array<int, string>  $roles
     */
    public function canViewRoles(array $roles): static
    {
        $this->permissions ??= [];
        $this->permissions['view'] = array_values($roles);

        return $this;
    }

    /**
     * @param  array<int, string>  $roles
     */
    public function canEditRoles(array $roles): static
    {
        $this->permissions ??= [];
        $this->permissions['edit'] = array_values($roles);

        return $this;
    }

    /**
     * @return array{view?: array<int, string>, edit?: array<int, string>}|null
     */
    public function getPermissions(): ?array
    {
        return $this->permissions;
    }

    /**
     * @param  array<int, string>  $roles
     */
    public function isViewableBy(array $roles): bool
    {
        return FieldRbac::canView(['permissions' => $this->permissions], $roles);
    }

    /**
     * @param  array<int, string>  $roles
     */
    public function isEditableBy(array $roles): bool
    {
        return FieldRbac::canEdit(['permissions' => $this->permissions], $roles);
    }

    /**
     * Serializes the field into the `Field` contract in `types.ts`.
     *
     * @return array<string, mixed>
     */
    public function toArray(): array
    {
        $data = [
            'name' => $this->name,
            'kind' => $this->kind,
            'label' => $this->label,
            'required' => $this->required,
            'numericOptions' => false,
            'columnSpan' => $this->columnSpan,
            'disabled' => $this->disabled,
            'collapsible' => false,
            'collapsed' => false,
            'inline' => false,
        ];

        if ($this->placeholder !== null) {
            $data['placeholder'] = $this->placeholder;
        }
        if ($this->helperText !== null) {
            $data['helperText'] = $this->helperText;
        }
        if ($this->readOnly) {
            $data['readOnly'] = true;
        }
        if ($this->autofocus) {
            $data['autofocus'] = true;
        }
        if ($this->hint !== null) {
            $data['hint'] = $this->hint;
        }
        if ($this->hintIcon !== null) {
            $data['hintIcon'] = $this->hintIcon;
        }
        if ($this->hasDefault) {
            $data['default'] = $this->default;
        }
        if ($this->visibleWhen !== null) {
            $data['visibleWhen'] = $this->visibleWhen;
        }
        if ($this->permissions !== null) {
            $data['permissions'] = $this->permissions;
        }

        return $data;
    }
}
