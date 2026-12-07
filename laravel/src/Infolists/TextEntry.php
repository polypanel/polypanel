<?php

declare(strict_types=1);

namespace PolyPanel\Infolists;

class TextEntry extends Entry
{
    /** @var array<string, mixed> */
    private array $format = ['type' => 'text'];

    public static function make(string $name): static
    {
        return new static($name);
    }

    public function money(string $currency = 'USD'): static
    {
        $this->format = ['type' => 'money', 'currency' => $currency];

        return $this;
    }

    public function numeric(int $decimals = 0): static
    {
        $this->format = ['type' => 'number', 'decimals' => $decimals];

        return $this;
    }

    public function date(): static
    {
        $this->format = ['type' => 'date'];

        return $this;
    }

    public function dateTime(): static
    {
        $this->format = ['type' => 'date_time'];

        return $this;
    }

    /**
     * @param  array<string, string>  $colors
     */
    public function colors(array $colors): static
    {
        $pairs = [];
        foreach ($colors as $value => $color) {
            $pairs[] = [(string) $value, (string) $color];
        }
        $this->format = ['type' => 'badge', 'colors' => $pairs];

        return $this;
    }

    protected function entryFormat(): array
    {
        return $this->format;
    }
}
