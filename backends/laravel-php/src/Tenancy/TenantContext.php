<?php

declare(strict_types=1);

namespace PolyPanel\Tenancy;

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
}
