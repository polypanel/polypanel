<?php

declare(strict_types=1);

namespace PolyPanel\Http\Controllers;

use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use PolyPanel\Panel;

/**
 * Handles `GET /{panel}` on a tenant-enabled panel, redirecting the signed-in user
 * to their first accessible tenant.
 */
class TenantController
{
    public function choose(Request $request): RedirectResponse
    {
        $panel = $request->attributes->get('polypanel.panel');
        if (! $panel instanceof Panel || $panel->getTenancy() === null) {
            abort(404);
        }

        $tenancy = $panel->getTenancy();
        $tenants = $tenancy->tenantsOf($request->user());
        if ($tenants === []) {
            abort(403, 'You do not belong to any tenant.');
        }

        $firstSlug = $tenancy->slugOf($tenants[0]);

        return redirect()->to(rtrim($panel->getPath(), '/').'/'.$firstSlug);
    }
}
