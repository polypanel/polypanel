<?php

declare(strict_types=1);

namespace PolyPanel\Infolists;

class IconEntry extends Entry
{
    public static function make(string $name): static
    {
        return new static($name);
    }

    public function boolean(): static
    {
        return $this;
    }

    protected function entryFormat(): array
    {
        return ['type' => 'boolean'];
    }
}
