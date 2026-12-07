<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

class DatePicker extends Field
{
    public static function make(string $name): static
    {
        return new static($name, 'date');
    }

    protected function kindValidationRules(): array
    {
        return ['date'];
    }
}
