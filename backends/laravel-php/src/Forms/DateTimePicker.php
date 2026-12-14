<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

class DateTimePicker extends Field
{
    public static function make(string $name): static
    {
        return new static($name, 'date_time');
    }

    protected function kindValidationRules(): array
    {
        return ['date'];
    }
}
