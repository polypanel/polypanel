<?php

declare(strict_types=1);

namespace PolyPanel\Tenancy;

use Closure;
use Illuminate\Support\Facades\Config;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\File;
use InvalidArgumentException;

/**
 * Manages per-tenant database connections for Multi-Database Multi-Tenancy:
 * dynamically configures connections, switches Laravel's default DB connection safely,
 * restores the landlord connection after each request/task, and provisions new tenant DBs.
 */
class TenantDatabaseManager
{
    public function __construct(private readonly TenantContext $context) {}

    /**
     * Resolves the Laravel database connection configuration array for `$tenant`.
     *
     * @return array<string, mixed>
     */
    public function resolveConfig(Tenancy $tenancy, object $tenant): array
    {
        $resolver = $tenancy->getConnectionResolver();
        if ($resolver !== null) {
            return $resolver($tenant);
        }

        $landlordName = $tenancy->getLandlordConnection();
        $base = Config::get("database.connections.{$landlordName}");
        if (! is_array($base)) {
            throw new InvalidArgumentException("Landlord database connection [{$landlordName}] is not configured.");
        }

        $dbCol = $tenancy->getDatabaseColumn();
        $database = $tenant->{$dbCol} ?? null;
        if (! is_string($database) || trim($database) === '') {
            throw new InvalidArgumentException("Tenant [{$tenancy->slugOf($tenant)}] is missing a database name in column [{$dbCol}].");
        }

        $base['database'] = $database;

        return $base;
    }

    /**
     * Registers and activates the tenant's dedicated DB connection, returning its connection name.
     */
    public function configureAndSwitch(Tenancy $tenancy, object $tenant): string
    {
        $slug = preg_replace('/[^a-zA-Z0-9_]/', '_', $tenancy->slugOf($tenant)) ?: (string) ($tenant->id ?? 'tenant');
        $connectionName = "polypanel_tenant_{$slug}";
        $config = $this->resolveConfig($tenancy, $tenant);

        Config::set("database.connections.{$connectionName}", $config);
        DB::purge($connectionName);
        DB::setDefaultConnection($connectionName);

        return $connectionName;
    }

    /**
     * Restores the landlord connection as Laravel's default connection.
     */
    public function restoreLandlord(string $landlordConnection): void
    {
        DB::setDefaultConnection($landlordConnection);
    }

    /**
     * Runs `$callback` scoped to `$tenant` (supporting both Single-DB and Multi-DB modes),
     * always restoring the previous context and landlord DB connection afterward.
     *
     * @template T
     *
     * @param  Closure(): T  $callback
     * @return T
     */
    public function runForTenant(Tenancy $tenancy, object $tenant, Closure $callback): mixed
    {
        $previousDefault = DB::getDefaultConnection();
        $landlord = $tenancy->getLandlordConnection();
        $connectionName = null;
        $previousContext = $this->context->snapshot();

        if ($tenancy->isMultiDatabase()) {
            $connectionName = $this->configureAndSwitch($tenancy, $tenant);
        }

        $this->context->set(
            id: $tenant->id,
            slug: $tenancy->slugOf($tenant),
            name: $tenancy->titleOf($tenant),
            record: $tenant,
            mode: $tenancy->mode(),
            ownershipColumn: $tenancy->getOwnershipColumn(),
            connectionName: $connectionName,
            landlordConnection: $landlord,
        );

        try {
            return $callback();
        } finally {
            $this->context->restore($previousContext);
            if ($tenancy->isMultiDatabase()) {
                $this->restoreLandlord($previousDefault);
            }
        }
    }

    /**
     * Provisions a new tenant database (creating the SQLite file when driver is sqlite)
     * and optionally executes `$migrator` on that tenant's dedicated connection.
     */
    public function provisionDatabase(Tenancy $tenancy, object $tenant, ?Closure $migrator = null): string
    {
        $config = $this->resolveConfig($tenancy, $tenant);
        if (($config['driver'] ?? null) === 'sqlite' && isset($config['database']) && $config['database'] !== ':memory:') {
            $path = (string) $config['database'];
            File::ensureDirectoryExists(dirname($path));
            if (! File::exists($path)) {
                File::put($path, '');
            }
        }

        $connectionName = '';
        $this->runForTenant($tenancy, $tenant, function () use (&$connectionName, $migrator): void {
            $connectionName = DB::getDefaultConnection();
            if ($migrator !== null) {
                $migrator($connectionName);
            }
        });

        return $connectionName;
    }
}
