<?php

declare(strict_types=1);

namespace PolyPanel\Tenancy;

use Illuminate\Contracts\Database\Query\Builder;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Support\Facades\Schema;
use PolyPanel\PanelRegistry;

/**
 * Request- and task-scoped active tenant context (Octane-safe; always cleared after request).
 */
class TenantContext
{
    private int|string|null $id = null;

    private ?string $slug = null;

    private ?string $name = null;

    private ?object $record = null;

    private ?TenancyMode $mode = null;

    private ?string $ownershipColumn = null;

    private ?string $connectionName = null;

    private ?string $landlordConnection = null;

    /** @var array<string, bool> Whether each table's rows belong to the active tenant. */
    private array $scopedTables = [];

    public function set(
        int|string $id,
        string $slug,
        string $name,
        object $record,
        TenancyMode $mode,
        string $ownershipColumn,
        ?string $connectionName = null,
        ?string $landlordConnection = null,
    ): void {
        $this->id = $id;
        $this->slug = $slug;
        $this->name = $name;
        $this->record = $record;
        $this->mode = $mode;
        $this->ownershipColumn = $ownershipColumn;
        $this->connectionName = $connectionName;
        $this->landlordConnection = $landlordConnection;
        $this->scopedTables = [];
    }

    public function clear(): void
    {
        $this->id = null;
        $this->slug = null;
        $this->name = null;
        $this->record = null;
        $this->mode = null;
        $this->ownershipColumn = null;
        $this->connectionName = null;
        $this->landlordConnection = null;
        $this->scopedTables = [];
    }

    /**
     * Captures the current state so nested scopes can put it back with `restore()`.
     */
    public function snapshot(): self
    {
        return clone $this;
    }

    public function restore(self $snapshot): void
    {
        foreach (get_object_vars($snapshot) as $property => $value) {
            $this->{$property} = $value;
        }
    }

    public function active(): bool
    {
        return $this->id !== null;
    }

    public function id(): int|string|null
    {
        return $this->id;
    }

    public function idAsString(): ?string
    {
        return $this->id !== null ? (string) $this->id : null;
    }

    public function slug(): ?string
    {
        return $this->slug;
    }

    public function name(): ?string
    {
        return $this->name;
    }

    public function record(): ?object
    {
        return $this->record;
    }

    public function mode(): ?TenancyMode
    {
        return $this->mode;
    }

    public function isSingleDatabase(): bool
    {
        return $this->active() && $this->mode === TenancyMode::SingleDatabase;
    }

    public function isMultiDatabase(): bool
    {
        return $this->active() && $this->mode === TenancyMode::MultiDatabase;
    }

    public function ownershipColumn(): ?string
    {
        return $this->ownershipColumn;
    }

    public function connectionName(): ?string
    {
        return $this->connectionName;
    }

    public function landlordConnection(): ?string
    {
        return $this->landlordConnection;
    }

    /**
     * Whether rows of `$table` belong to the active tenant in Single-Database mode: the table has
     * the ownership column, and no resource of a tenant panel shares it with every tenant through
     * `scopedToTenant()`.
     */
    public function scopes(string $table): bool
    {
        if (! $this->isSingleDatabase() || $this->ownershipColumn === null) {
            return false;
        }

        return $this->scopedTables[$table] ??= ! $this->isSharedByResource($table)
            && Schema::hasColumn($table, $this->ownershipColumn);
    }

    /**
     * Limits `$query` to the active tenant's rows when `$table` belongs to tenants.
     *
     * @template TQuery of Builder
     *
     * @param  TQuery  $query
     * @return TQuery
     */
    public function scope(Builder $query, string $table): Builder
    {
        if ($this->scopes($table)) {
            $query->where("{$table}.{$this->ownershipColumn}", $this->id);
        }

        return $query;
    }

    /**
     * `$values` with the active tenant's key when `$table` belongs to tenants.
     *
     * @param  array<string, mixed>  $values
     * @return array<string, mixed>
     */
    public function own(array $values, string $table): array
    {
        if ($this->scopes($table)) {
            $values[(string) $this->ownershipColumn] = $this->id;
        }

        return $values;
    }

    /**
     * Whether every key in `$ids` is a row of `$related` the active tenant may link to.
     *
     * @param  array<int|string, mixed>  $ids
     */
    public function ownsAll(Model $related, array $ids): bool
    {
        $table = $related->getTable();
        if ($ids === [] || ! $this->scopes($table)) {
            return true;
        }

        $ids = array_unique(array_map(static fn (mixed $id): string => is_scalar($id) ? (string) $id : '', $ids));

        return $this->scope($related->newQueryWithoutScopes(), $table)
            ->whereIn($related->getQualifiedKeyName(), $ids)
            ->count() === count($ids);
    }

    private function isSharedByResource(string $table): bool
    {
        $shared = false;
        foreach (app(PanelRegistry::class)->all() as $panel) {
            if ($panel->getTenancy() === null) {
                continue;
            }
            foreach ($panel->getResources() as $resource) {
                if ($resource->tableName() !== $table) {
                    continue;
                }
                if ($resource->scopedToTenant()) {
                    return false;
                }
                $shared = true;
            }
        }

        return $shared;
    }
}
