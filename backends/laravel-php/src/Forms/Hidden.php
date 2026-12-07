<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

class Hidden extends Field
{
    public static function make(string $name): static
    {
        return new static($name, 'hidden');
    }
}
