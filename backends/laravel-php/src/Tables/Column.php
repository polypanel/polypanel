<?php

declare(strict_types=1);

namespace PolyPanel\Tables;

use PolyPanel\Support\Str;

/**
 * Base class for table columns.
 */
abstract class Column
{
    protected string $name;

    protected string $label;

    protected bool $sortable = false;

    protected bool $searchable = false;

    protected bool $toggleable = false;

    protected ?int $limit = null;

    protected ?string $description = null;

    protected ?string $tooltip = null;

    protected ?string $alignment = null;

    protected bool $since = false;

    protected ?string $group = null;

    public function __construct(string $name)
    {
        $this->name = $name;
        $this->label = Str::headline($name);
    }

    public function getName(): string
    {
        return $this->name;
    }

    public function getLabel(): string
    {
        return $this->label;
    }

    public function isSortable(): bool
    {
        return $this->sortable;
    }

    public function isSearchable(): bool
    {
        return $this->searchable;
    }

    public function isEditable(): bool
    {
        return false;
    }

    /**
     * Validation rules when this column is edited inline.
     *
     * @return array<int, mixed>
     */
    public function editableValidationRules(): array
    {
        return [];
    }

    public function label(string $label): static
    {
        $this->label = $label;

        return $this;
    }

    public function sortable(bool $sortable = true): static
    {
        $this->sortable = $sortable;

        return $this;
    }

    public function searchable(bool $searchable = true): static
    {
        $this->searchable = $searchable;

        return $this;
    }

    public function toggleable(bool $toggleable = true): static
    {
        $this->toggleable = $toggleable;

        return $this;
    }

    public function limit(int $limit): static
    {
        $this->limit = $limit;

        return $this;
    }

    public function description(string $column): static
    {
        $this->description = $column;

        return $this;
    }

    public function tooltip(string $tooltip): static
    {
        $this->tooltip = $tooltip;

        return $this;
    }

    public function alignment(string $alignment): static
    {
        $this->alignment = $alignment;

        return $this;
    }

    public function group(string $group): static
    {
        $this->group = $group;

        return $this;
    }

    /**
     * @return array<string, mixed>
     */
    abstract protected function format(): array;

    /**
     * Serializes into the `Column` contract in `types.ts`.
     *
     * @return array<string, mixed>
     */
    public function toArray(): array
    {
        $data = [
            'name' => $this->name,
            'label' => $this->label,
            'sortable' => $this->sortable,
            'searchable' => $this->searchable,
            'format' => $this->format(),
            'toggleable' => $this->toggleable,
        ];

        if ($this->limit !== null) {
            $data['limit'] = $this->limit;
        }
        if ($this->description !== null) {
            $data['description'] = $this->description;
        }
        if ($this->tooltip !== null) {
            $data['tooltip'] = $this->tooltip;
        }
        if ($this->alignment !== null) {
            $data['alignment'] = $this->alignment;
        }
        if ($this->since) {
            $data['since'] = true;
        }
        if ($this->group !== null) {
            $data['group'] = $this->group;
        }

        return $data;
    }
}
