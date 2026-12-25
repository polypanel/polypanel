<?php

declare(strict_types=1);

namespace PolyPanel\Http\Middleware;

use Closure;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;
use PolyPanel\Engine\Drivers\DatabaseDriver;
use PolyPanel\Engine\Drivers\SchemaDriver;
use PolyPanel\Panel;
use PolyPanel\PanelRegistry;
use PolyPanel\Tenancy\TenantContext;
use PolyPanel\Tenancy\TenantDatabaseManager;
use Symfony\Component\HttpFoundation\Response;

/**
 * Resolves the `{tenant}` route parameter against the landlord database, verifies user
 * membership, populates `TenantContext`, and — in `MultiDatabase` mode — switches Laravel's
 * default DB connection for the duration of the request (always restoring it in `finally`).
 */
class ResolveTenant
{
    public function __construct(
        private readonly PanelRegistry $panels,
        private readonly TenantContext $context,
        private readonly TenantDatabaseManager $dbManager,
        private readonly SchemaDriver $schemaDriver,
    ) {}

    public function handle(Request $request, Closure $next, string $panelId): Response
    {
        $panel = $this->panels->get($panelId);
        if (! $panel instanceof Panel || $panel->getTenancy() === null) {
            return $next($request);
        }

        $tenancy = $panel->getTenancy();
        $slug = (string) $request->route('tenant', '');
        $tenant = $tenancy->findForUser($slug, $request->user());
        if ($tenant === null) {
            abort(404);
        }

        $previousDefault = DB::getDefaultConnection();
        $landlord = $tenancy->getLandlordConnection();
        $connectionName = null;

        if ($tenancy->isMultiDatabase()) {
            $connectionName = $this->dbManager->configureAndSwitch($tenancy, $tenant);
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

        if ($this->schemaDriver instanceof DatabaseDriver) {
            $this->schemaDriver->clearMemo();
        }

        // Remove `{tenant}` from route parameters so downstream controllers keep identical signatures.
        $request->route()?->forgetParameter('tenant');

        try {
            return $next($request);
        } finally {
            $this->context->clear();
            if ($tenancy->isMultiDatabase()) {
                $this->dbManager->restoreLandlord($previousDefault);
            }
            if ($this->schemaDriver instanceof DatabaseDriver) {
                $this->schemaDriver->clearMemo();
            }
        }
    }
}
