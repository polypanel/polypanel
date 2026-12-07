<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

class TimePicker extends Field
{
    public static function make(string $name): static
    {
        return new static($name, 'time');
    }
}
