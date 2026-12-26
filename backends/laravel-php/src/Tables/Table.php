<?php

declare(strict_types=1);

namespace PolyPanel\Tables;

use Closure;
use PolyPanel\Actions\Action;
use PolyPanel\Actions\ActionGroup;

/**
 * Table schema definition: columns, filters, sorting, pagination, and actions.
 */
class Table
{
    /** @var array<int, Column> */
    private array $columns = [];

    /** @var array<int, Filter> */
    private array $filters = [];

    /** @var array<int, Action> */
    private array $actions = [];

    /** @var array<int, Action> */
    private array $bulkActions = [];

    /** @var array<int, Action> */
    private array $headerActions = [];

    private int $nextGroupId = 1;

    private ?string $defaultSortColumn = null;

    private string $defaultSortDirection = 'asc';

    /** @var array<int, int> */
    private array $perPageOptions = [10, 25, 50];

    private bool $bulkDelete = true;

    private bool $striped = false;

    private bool $exportable = false;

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

    /**
     * @param  array<int, Action|ActionGroup>  $actions
     */
    public function actions(array $actions): static
    {
        $this->actions = $this->flattenActions($actions);

        return $this;
    }

    /**
     * @return array<int, Action>
     */
    public function getActions(): array
    {
        return $this->actions;
    }

    /**
     * @param  array<int, Action|ActionGroup>  $actions
     */
    public function bulkActions(array $actions): static
    {
        $this->bulkActions = $this->flattenActions($actions);

        return $this;
    }

    /**
     * @return array<int, Action>
     */
    public function getBulkActions(): array
    {
        return $this->bulkActions;
    }

    /**
     * @param  array<int, Action|ActionGroup>  $actions
     */
    public function headerActions(array $actions): static
    {
        $this->headerActions = $this->flattenActions($actions);

        return $this;
    }

    /**
     * @return array<int, Action>
     */
    public function getHeaderActions(): array
    {
        return $this->headerActions;
    }

    public function findAction(string $scope, string $name): ?Action
    {
        $list = match ($scope) {
            'record' => $this->actions,
            'bulk' => $this->bulkActions,
            'header' => $this->headerActions,
            default => [],
        };

        foreach ($list as $action) {
            if ($action->getName() === $name) {
                return $action;
            }
        }

        return null;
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

    public function exportable(bool $exportable = true): static
    {
        $this->exportable = $exportable;

        return $this;
    }

    public function isExportable(): bool
    {
        return $this->exportable;
    }

    /**
     * A copy without the columns, filters, and default sort that `$hides` matches by column name.
     *
     * @param  Closure(string): bool  $hides
     */
    public function without(Closure $hides): static
    {
        $copy = clone $this;
        $copy->columns = array_values(array_filter($this->columns, static fn (Column $column): bool => ! $hides($column->getName())));
        $copy->filters = array_values(array_filter($this->filters, static fn (Filter $filter): bool => ! $hides($filter->getColumn())));
        if ($this->defaultSortColumn !== null && $hides($this->defaultSortColumn)) {
            $copy->defaultSortColumn = null;
        }

        return $copy;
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
            'exportable' => $this->exportable,
            'reorderColumn' => null,
            'actions' => array_map(static fn (Action $action): array => $action->toArray(), $this->actions),
            'bulkActions' => array_map(static fn (Action $action): array => $action->toArray(), $this->bulkActions),
            'headerActions' => array_map(static fn (Action $action): array => $action->toArray(), $this->headerActions),
        ];
    }

    /**
     * @param  array<int, Action|ActionGroup>  $items
     * @return array<int, Action>
     */
    private function flattenActions(array $items): array
    {
        $out = [];
        foreach ($items as $item) {
            if ($item instanceof ActionGroup) {
                foreach ($item->expand($this->nextGroupId++) as $grouped) {
                    $out[] = $grouped;
                }
            } else {
                $out[] = $item;
            }
        }

        return $out;
    }
}
