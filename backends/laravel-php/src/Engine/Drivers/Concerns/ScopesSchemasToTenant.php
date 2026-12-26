<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Drivers\Concerns;

use PolyPanel\Engine\SchemaRecord;
use PolyPanel\Tenancy\TenantContext;

/**
 * Keeps each tenant's schemas apart in drivers whose storage has no tenant column.
 *
 * Schemas written while a tenant is active belong to that tenant. Schemas compiled from code
 * outside a tenant are shared: tenants read them until they save their own version of the key.
 */
trait ScopesSchemasToTenant
{
    /**
     * All versions of `$key` stored in exactly `$scope`, keyed by version number.
     *
     * @return array<int, SchemaRecord>
     */
    abstract private function versionsIn(string $scope, string $key): array;

    /**
     * @return array<int, string>
     */
    abstract private function keysIn(string $scope): array;

    /**
     * Storage scope of the active tenant, or `''` outside a tenant.
     */
    private function tenantScope(): string
    {
        if (! function_exists('app') || ! app()->bound(TenantContext::class)) {
            return '';
        }
        /** @var TenantContext $context */
        $context = app(TenantContext::class);
        if (! $context->active()) {
            return '';
        }

        return "{$context->mode()?->value}:{$context->idAsString()}";
    }

    /**
     * Versions of `$key` the active tenant can read: its own, preceded by the shared versions
     * they were based on.
     *
     * @return array<int, SchemaRecord>
     */
    private function visibleVersions(string $key): array
    {
        $scope = $this->tenantScope();
        $own = $this->versionsIn($scope, $key);
        if ($scope === '') {
            return $own;
        }

        $before = $own !== [] ? min(array_keys($own)) : PHP_INT_MAX;
        $shared = array_filter(
            $this->versionsIn('', $key),
            static fn (SchemaRecord $record): bool => $record->source === 'code' && $record->version < $before,
        );

        return $own + $shared;
    }

    /**
     * @return array<int, string>
     */
    private function visibleKeys(): array
    {
        return array_values(array_unique([...$this->keysIn(''), ...$this->keysIn($this->tenantScope())]));
    }

    public function get(string $key, ?int $version = null): ?SchemaRecord
    {
        $versions = $this->visibleVersions($key);
        if ($versions === []) {
            return null;
        }

        return $versions[$version ?? max(array_keys($versions))] ?? null;
    }

    public function all(?string $source = null): array
    {
        $records = [];
        foreach ($this->visibleKeys() as $key) {
            $latest = $this->get($key);
            if ($latest !== null && ($source === null || $latest->source === $source)) {
                $records[] = $latest;
            }
        }

        return $records;
    }

    public function versions(string $key): array
    {
        $versions = $this->visibleVersions($key);
        krsort($versions);

        return array_values($versions);
    }
}
