<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

/**
 * Boolean toggle switch form field.
 */
class Toggle extends Field
{
    public static function make(string $name): static
    {
        return new static($name, 'toggle');
    }

    protected function kindValidationRules(): array
    {
        return ['boolean'];
    }
}
