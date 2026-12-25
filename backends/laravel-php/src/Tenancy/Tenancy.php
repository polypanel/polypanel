<?php

declare(strict_types=1);

namespace PolyPanel\Tenancy;

use Closure;
use Illuminate\Support\Facades\DB;
use PolyPanel\Support\Str;

/**
 * Configures multi-tenancy for a PolyPanel `Panel` in either:
 * - **Single-Database mode (`->singleDatabase()`):** shared DB with strict row-level isolation.
 * - **Multi-Database mode (`->multiDatabase()`):** dedicated database connection per tenant.
 */
class Tenancy
{
    private string $table;

    private string $slugAttribute = 'slug';

    private string $titleAttribute = 'name';

    private string $ownershipColumn;

    private string $pivotTable;

    private string $pivotUserColumn = 'user_id';

    private string $pivotTenantColumn;

    private string $label;

    private TenancyMode $mode = TenancyMode::SingleDatabase;

    private ?string $landlordConnection = null;

    private string $databaseColumn = 'database';

    /** @var (Closure(object): array<string, mixed>)|null */
    private ?Closure $connectionResolver = null;

    public function __construct(string $table = 'teams')
    {
        $this->table = $table;
        $singular = Str::singular($table);
        $this->ownershipColumn = "{$singular}_id";
        $this->pivotTable = "{$singular}_user";
        $this->pivotTenantColumn = "{$singular}_id";
        $this->label = Str::headline($singular);
    }

    public static function make(string $table = 'teams'): static
    {
        return new static($table);
    }

    public function singleDatabase(): static
    {
        $this->mode = TenancyMode::SingleDatabase;

        return $this;
    }

    /**
     * Enable database-per-tenant isolation.
     *
     * @param  (Closure(object): array<string, mixed>)|null  $connectionResolver  Optional callback returning a full Laravel DB connection config array for the tenant row. When null, PolyPanel clones the landlord connection config and replaces `database` with `$tenant->{$databaseColumn}`.
     */
    public function multiDatabase(?Closure $connectionResolver = null, string $databaseColumn = 'database'): static
    {
        $this->mode = TenancyMode::MultiDatabase;
        $this->connectionResolver = $connectionResolver;
        $this->databaseColumn = $databaseColumn;

        return $this;
    }

    public function mode(): TenancyMode
    {
        return $this->mode;
    }

    public function isSingleDatabase(): bool
    {
        return $this->mode === TenancyMode::SingleDatabase;
    }

    public function isMultiDatabase(): bool
    {
        return $this->mode === TenancyMode::MultiDatabase;
    }

    public function landlordConnection(?string $connection): static
    {
        $this->landlordConnection = $connection;

        return $this;
    }

    public function getLandlordConnection(): string
    {
        if ($this->landlordConnection !== null) {
            return $this->landlordConnection;
        }

        if (function_exists('app') && app()->bound(TenantContext::class)) {
            $fromContext = app(TenantContext::class)->landlordConnection();
            if ($fromContext !== null && $fromContext !== '') {
                return $fromContext;
            }
        }

        return (string) config('database.default', 'sqlite');
    }

    public function slugAttribute(string $column): static
    {
        $this->slugAttribute = $column;

        return $this;
    }

    public function titleAttribute(string $column): static
    {
        $this->titleAttribute = $column;

        return $this;
    }

    public function ownership(string $column): static
    {
        $this->ownershipColumn = $column;

        return $this;
    }

    public function members(string $pivotTable, string $userColumn = 'user_id', ?string $tenantColumn = null): static
    {
        $this->pivotTable = $pivotTable;
        $this->pivotUserColumn = $userColumn;
        $this->pivotTenantColumn = $tenantColumn ?? $this->ownershipColumn;

        return $this;
    }

    public function label(string $label): static
    {
        $this->label = $label;

        return $this;
    }

    public function getTable(): string
    {
        return $this->table;
    }

    public function getSlugAttribute(): string
    {
        return $this->slugAttribute;
    }

    public function getTitleAttribute(): string
    {
        return $this->titleAttribute;
    }

    public function getOwnershipColumn(): string
    {
        return $this->ownershipColumn;
    }

    public function getPivotTable(): string
    {
        return $this->pivotTable;
    }

    public function getPivotUserColumn(): string
    {
        return $this->pivotUserColumn;
    }

    public function getPivotTenantColumn(): string
    {
        return $this->pivotTenantColumn;
    }

    public function getLabel(): string
    {
        return $this->label;
    }

    public function getDatabaseColumn(): string
    {
        return $this->databaseColumn;
    }

    /**
     * @return (Closure(object): array<string, mixed>)|null
     */
    public function getConnectionResolver(): ?Closure
    {
        return $this->connectionResolver;
    }

    /**
     * Lists all tenants the user belongs to, always queried on the landlord connection.
     *
     * @return array<int, object>
     */
    public function tenantsOf(mixed $user): array
    {
        if ($user === null || ! isset($user->id)) {
            return [];
        }

        return DB::connection($this->getLandlordConnection())
            ->table($this->table)
            ->join(
                $this->pivotTable,
                "{$this->pivotTable}.{$this->pivotTenantColumn}",
                '=',
                "{$this->table}.id"
            )
            ->where("{$this->pivotTable}.{$this->pivotUserColumn}", $user->id)
            ->select("{$this->table}.*")
            ->orderBy("{$this->table}.{$this->titleAttribute}")
            ->get()
            ->all();
    }

    /**
     * Finds a tenant by slug on the landlord connection and verifies user membership.
     */
    public function findForUser(string $slug, mixed $user): ?object
    {
        if ($user === null || ! isset($user->id)) {
            return null;
        }

        $landlord = DB::connection($this->getLandlordConnection());
        $tenant = $landlord->table($this->table)
            ->where($this->slugAttribute, $slug)
            ->first();

        if ($tenant === null) {
            return null;
        }

        $isMember = $landlord->table($this->pivotTable)
            ->where($this->pivotUserColumn, $user->id)
            ->where($this->pivotTenantColumn, $tenant->id)
            ->exists();

        return $isMember ? $tenant : null;
    }

    public function slugOf(object $tenant): string
    {
        return (string) ($tenant->{$this->slugAttribute} ?? '');
    }

    public function titleOf(object $tenant): string
    {
        return (string) ($tenant->{$this->titleAttribute} ?? '');
    }
}
