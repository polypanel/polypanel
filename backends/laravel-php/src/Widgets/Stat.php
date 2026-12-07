<?php

declare(strict_types=1);

namespace PolyPanel\Widgets;

use Closure;
use Illuminate\Support\Facades\DB;

/**
 * Dashboard stat card widget: count, sum, avg, or custom value.
 */
class Stat extends Widget
{
    private string $label;

    private ?string $description = null;

    private string $color = 'primary';

    private ?string $icon = null;

    private ?string $prefix = null;

    /** @var Closure(): (int|float) */
    private Closure $resolver;

    /**
     * @param  Closure(): (int|float)  $resolver
     */
    private function __construct(string $label, Closure $resolver)
    {
        $this->label = $label;
        $this->resolver = $resolver;
    }

    public static function make(string $label, int|float|Closure $value): static
    {
        $resolver = $value instanceof Closure ? $value : static fn (): int|float => $value;

        return new static($label, $resolver);
    }

    public static function count(string $label, string $table): static
    {
        return new static($label, static fn (): int => DB::table($table)->count());
    }

    public static function sum(string $label, string $table, string $column): static
    {
        return new static($label, static fn (): float => (float) DB::table($table)->sum($column));
    }

    public static function avg(string $label, string $table, string $column): static
    {
        return new static($label, static fn (): float => round((float) (DB::table($table)->avg($column) ?? 0), 2));
    }

    public function description(string $description): static
    {
        $this->description = $description;

        return $this;
    }

    public function color(string $color): static
    {
        $this->color = $color;

        return $this;
    }

    public function icon(string $icon): static
    {
        $this->icon = $icon;

        return $this;
    }

    public function prefix(string $prefix): static
    {
        $this->prefix = $prefix;

        return $this;
    }

    public function resolve(int $id): array
    {
        return [
            'id' => $id,
            'type' => 'stat',
            'label' => $this->label,
            'value' => ($this->resolver)(),
            'description' => $this->description,
            'color' => $this->color,
            'icon' => $this->icon,
            'prefix' => $this->prefix,
            'polling' => $this->polling,
        ];
    }
}
