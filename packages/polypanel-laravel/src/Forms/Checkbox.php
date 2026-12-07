<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * Boolean checkbox form field.
 */
class Checkbox extends Field
{
    public static function make(string $name): static
    {
        return new static($name, 'checkbox');
    }

    protected function kindValidationRules(): array
    {
        return ['boolean'];
    }
}
