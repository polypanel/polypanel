<?php

declare(strict_types=1);

namespace PolyPanel\Tables;

/**
 * Table schema definition: columns, filters, sorting, pagination, and actions.
 */
class Table
{
    /** @var array<int, Column> */
    private array $columns = [];

    /** @var array<int, Filter> */
    private array $filters = [];

    private ?string $defaultSortColumn = null;

    private string $defaultSortDirection = 'asc';

    /** @var array<int, int> */
    private array $perPageOptions = [10, 25, 50];

    private bool $bulkDelete = true;

    private bool $striped = false;

    public static function make(): static
    {
        return new static();
    }

    /**
     * @param  array<int, Column>  $columns
     */
    public function columns(array $columns): static
    {
        $this->columns = $columns;

        return $this;
    }

    /**
     * @return array<int, Column>
     */
    public function getColumns(): array
    {
        return $this->columns;
    }

    public function findColumn(string $name): ?Column
    {
        foreach ($this->columns as $column) {
            if ($column->getName() === $name) {
                return $column;
            }
        }

        return null;
    }

    /**
     * @param  array<int, Filter>  $filters
     */
    public function filters(array $filters): static
    {
        $this->filters = $filters;

        return $this;
    }

    /**
     * @return array<int, Filter>
     */
    public function getFilters(): array
    {
        return $this->filters;
    }

    public function defaultSort(string $column, bool $descending = false): static
    {
        $this->defaultSortColumn = $column;
        $this->defaultSortDirection = $descending ? 'desc' : 'asc';

        return $this;
    }

    public function getDefaultSortColumn(): ?string
    {
        return $this->defaultSortColumn;
    }

    public function getDefaultSortDirection(): string
    {
        return $this->defaultSortDirection;
    }

    /**
     * @param  array<int, int>  $options
     */
    public function perPageOptions(array $options): static
    {
        $this->perPageOptions = array_values(array_map('intval', $options));

        return $this;
    }

    /**
     * @return array<int, int>
     */
    public function getPerPageOptions(): array
    {
        return $this->perPageOptions;
    }

    public function bulkDelete(bool $enabled = true): static
    {
        $this->bulkDelete = $enabled;

        return $this;
    }

    public function striped(bool $striped = true): static
    {
        $this->striped = $striped;

        return $this;
    }

    /**
     * @return array<int, string>
     */
    public function searchableColumns(): array
    {
        $names = [];
        foreach ($this->columns as $column) {
            if ($column->isSearchable()) {
                $names[] = $column->getName();
            }
        }

        return $names;
    }

    /**
     * @return array<int, string>
     */
    public function sortableColumns(): array
    {
        $names = [];
        foreach ($this->columns as $column) {
            if ($column->isSortable()) {
                $names[] = $column->getName();
            }
        }

        return $names;
    }

    /**
     * Serializes into the `TableSchema` contract in `types.ts`.
     *
     * @return array<string, mixed>
     */
    public function toSchema(bool $softDeletes = false): array
    {
        $filters = array_map(static fn (Filter $filter): array => $filter->toArray(), $this->filters);

        if ($softDeletes) {
            $filters[] = [
                'name' => 'trashed',
                'column' => 'deleted_at',
                'label' => 'Deleted records',
                'type' => 'select',
                'placeholder' => 'Without deleted',
                'options' => [
                    ['value' => 'with', 'label' => 'With deleted'],
                    ['value' => 'only', 'label' => 'Only deleted'],
                ],
            ];
        }

        return [
            'columns' => array_map(static fn (Column $column): array => $column->toArray(), $this->columns),
            'filters' => $filters,
            'searchable' => $this->searchableColumns() !== [],
            'perPageOptions' => $this->perPageOptions,
            'bulkDelete' => $this->bulkDelete,
            'striped' => $this->striped,
            'exportable' => false,
            'reorderColumn' => null,
            'actions' => [],
            'bulkActions' => [],
            'headerActions' => [],
        ];
    }
}
