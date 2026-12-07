<?php

declare(strict_types=1);

namespace PolyPanel\Facades;

use Illuminate\Support\Facades\Facade;
use PolyPanel\Panel;
use PolyPanel\PanelRegistry;

/**
 * @method static void register(Panel $panel)
 * @method static Panel get(string $id)
 * @method static array<string, Panel> all()
 *
 * @see PanelRegistry
 */
class PolyPanel extends Facade
{
    protected static function getFacadeAccessor(): string
    {
        return PanelRegistry::class;
    }
}
