<?php

declare(strict_types=1);

namespace PolyPanel\Tables;

use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Model;
use PolyPanel\Support\Str;

/**
 * Base class for table filters.
 */
abstract class Filter
{
    protected string $name;

    protected string $column;

    protected string $label;

    public function __construct(string $name)
    {
        $this->name = $name;
        $this->column = $name;
        $this->label = Str::headline($name);
    }

    public function getName(): string
    {
        return $this->name;
    }

    public function getColumn(): string
    {
        return $this->column;
    }

    public function getLabel(): string
    {
        return $this->label;
    }

    public function column(string $column): static
    {
        $this->column = $column;

        return $this;
    }

    public function label(string $label): static
    {
        $this->label = $label;

        return $this;
    }

    /**
     * Applies this filter to the Eloquent query builder.
     *
     * @param  Builder<Model>  $query
     */
    abstract public function apply(Builder $query, string $value): void;

    /**
     * Human-readable indicator label when active, or null if not active.
     */
    public function indicator(string $value): ?string
    {
        return "{$this->label}: {$value}";
    }

    /**
     * Serializes into the `Filter` contract in `types.ts`.
     *
     * @return array<string, mixed>
     */
    abstract public function toArray(): array;
}
