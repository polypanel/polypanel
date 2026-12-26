<?php

declare(strict_types=1);

namespace PolyPanel\Widgets;

use Illuminate\Database\Query\Builder;
use Illuminate\Support\Facades\DB;
use PolyPanel\Tenancy\TenantContext;

/**
 * Base class for dashboard widgets.
 */
abstract class Widget
{
    protected ?int $polling = null;

    public function polling(int $seconds): static
    {
        $this->polling = max(1, $seconds);

        return $this;
    }

    /**
     * Resolves the widget into the `Widget` contract in `types.ts`.
     *
     * @return array<string, mixed>
     */
    abstract public function resolve(int $id): array;

    /**
     * The rows of `$table` a widget may read: the active tenant's own when the table belongs to
     * tenants, and every row otherwise.
     */
    protected static function rows(string $table): Builder
    {
        return app(TenantContext::class)->scope(DB::table($table), $table);
    }
}
