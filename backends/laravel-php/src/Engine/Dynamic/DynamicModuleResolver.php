<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Dynamic;

use PolyPanel\Engine\SchemaEngine;
use PolyPanel\Engine\SchemaRecord;
use PolyPanel\Panel;

/**
 * Resolves published dynamic modules stored in `SchemaEngine` for a `Panel`.
 */
class DynamicModuleResolver
{
    public function __construct(private readonly SchemaEngine $engine) {}

    /**
     * Returns all published dynamic schemas belonging to `$panel` that are not shadowed
     * by a traditional code-defined `Resource`.
     *
     * @return array<int, SchemaRecord>
     */
    public function forPanel(Panel $panel): array
    {
        if (! $panel->hasDynamicModules()) {
            return [];
        }

        $modules = [];
        foreach ($this->engine->all() as $record) {
            if ($record->status !== 'published') {
                continue;
            }
            if (($record->schema['panel'] ?? $panel->id()) !== $panel->id()) {
                continue;
            }
            $slug = self::slugFor($record);
            if ($slug === '' || $panel->findResource($slug) !== null) {
                continue;
            }
            $modules[] = $record;
        }

        return $modules;
    }

    public function findBySlug(Panel $panel, string $slug): ?SchemaRecord
    {
        foreach ($this->forPanel($panel) as $record) {
            if (self::slugFor($record) === $slug) {
                return $record;
            }
        }

        return null;
    }

    public static function slugFor(SchemaRecord $record): string
    {
        $slug = $record->schema['resource']['slug'] ?? null;
        if (is_string($slug) && $slug !== '') {
            return $slug;
        }

        $parts = explode('.', $record->key);

        return end($parts) ?: '';
    }
}
