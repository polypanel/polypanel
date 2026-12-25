<?php

declare(strict_types=1);

namespace PolyPanel\Engine;

use Closure;
use PolyPanel\Engine\Compile\CompileReport;
use PolyPanel\Engine\Compile\SchemaFilter;
use PolyPanel\Engine\Compile\SchemaScanner;
use PolyPanel\Engine\Drivers\SchemaDriver;

/**
 * Octane-safe, DI-managed schema compilation pipeline and runtime registry.
 *
 * Inspired by o-engine's Scanner → Filter → Driver architecture, enhanced with
 * SHA-256 hash deduplication, explicit schema versioning, and source protection.
 */
class SchemaEngine
{
    /** @var array<int, array{priority: int, scanner: SchemaScanner}> */
    private array $scanners = [];

    /** @var array<int, array{priority: int, filter: SchemaFilter}> */
    private array $filters = [];

    public function __construct(private SchemaDriver $driver) {}

    public function driver(): SchemaDriver
    {
        return $this->driver;
    }

    public function useDriver(SchemaDriver $driver): static
    {
        $this->driver = $driver;

        return $this;
    }

    public function registerScanner(SchemaScanner $scanner, int $priority = 100): static
    {
        $this->scanners[] = ['priority' => $priority, 'scanner' => $scanner];

        return $this;
    }

    public function registerFilter(SchemaFilter $filter, int $priority = 100): static
    {
        $this->filters[] = ['priority' => $priority, 'filter' => $filter];

        return $this;
    }

    /**
     * Runs all registered scanners in priority order, applies all filters, and persists into the driver.
     *
     * @param  (Closure(string, int, int): void)|null  $onScanner
     */
    public function compile(bool $force = false, ?Closure $onScanner = null): CompileReport
    {
        $scanners = $this->sortedScanners();
        $filters = $this->sortedFilters();
        $report = new CompileReport();
        $totalScanners = count($scanners);

        foreach ($scanners as $index => $scanner) {
            if ($onScanner !== null) {
                $onScanner($scanner->name(), $index + 1, $totalScanners);
            }

            foreach ($scanner->scan() as $key => $schema) {
                foreach ($filters as $filter) {
                    $schema = $filter->apply($key, $schema);
                }

                $result = $this->driver->put($key, $schema, source: 'code', status: 'published', force: $force);
                $report->record($result['status'], $result['record']);
            }
        }

        return $report;
    }

    /**
     * Registers a runtime schema (e.g. synthesized by AI or Visual Builder) directly into the driver.
     *
     * @param  array<string, mixed>  $schema
     * @return array{status: 'created'|'updated'|'unchanged'|'skipped', record: SchemaRecord}
     */
    public function registerSchema(
        string $key,
        array $schema,
        string $source = 'ai',
        string $status = 'published',
    ): array {
        foreach ($this->sortedFilters() as $filter) {
            $schema = $filter->apply($key, $schema);
        }

        return $this->driver->put($key, $schema, source: $source, status: $status, force: true);
    }

    public function get(string $key, ?int $version = null): ?SchemaRecord
    {
        return $this->driver->get($key, $version);
    }

    /**
     * @return array<int, SchemaRecord>
     */
    public function all(?string $source = null): array
    {
        return $this->driver->all($source);
    }

    /**
     * @return array<int, SchemaRecord>
     */
    public function versions(string $key): array
    {
        return $this->driver->versions($key);
    }

    /**
     * Publish the latest (or specified) version of `$key`, running all filters and linting.
     *
     * @return array{status: 'created'|'updated'|'unchanged'|'skipped', record: SchemaRecord}|null
     */
    public function publish(string $key, ?int $version = null): ?array
    {
        $record = $this->driver->get($key, $version);
        if ($record === null) {
            return null;
        }

        return $this->registerSchema($key, $record->schema, source: $record->source, status: 'published');
    }

    /**
     * Roll back `$key` to `$targetVersion` by creating a new published snapshot matching that version.
     *
     * @return array{status: 'created'|'updated'|'unchanged'|'skipped', record: SchemaRecord}|null
     */
    public function rollback(string $key, int $targetVersion): ?array
    {
        $target = $this->driver->get($key, $targetVersion);
        if ($target === null) {
            return null;
        }

        return $this->registerSchema($key, $target->schema, source: $target->source, status: 'published');
    }

    public function forget(string $key): void
    {
        $this->driver->forget($key);
    }

    /**
     * @return array<int, SchemaScanner>
     */
    private function sortedScanners(): array
    {
        $items = $this->scanners;
        usort($items, static fn (array $a, array $b): int => $a['priority'] <=> $b['priority']);

        return array_map(static fn (array $item): SchemaScanner => $item['scanner'], $items);
    }

    /**
     * @return array<int, SchemaFilter>
     */
    private function sortedFilters(): array
    {
        $items = $this->filters;
        usort($items, static fn (array $a, array $b): int => $a['priority'] <=> $b['priority']);

        return array_map(static fn (array $item): SchemaFilter => $item['filter'], $items);
    }
}
