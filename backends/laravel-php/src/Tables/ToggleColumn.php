<?php

declare(strict_types=1);

namespace PolyPanel\Tables;

/**
 * Inline editable boolean toggle column.
 */
class ToggleColumn extends Column
{
    public static function make(string $name): static
    {
        return new static($name);
    }

    public function isEditable(): bool
    {
        return true;
    }

    public function editableValidationRules(): array
    {
        return ['required', 'boolean'];
    }

    protected function format(): array
    {
        return ['type' => 'toggle'];
    }
}
