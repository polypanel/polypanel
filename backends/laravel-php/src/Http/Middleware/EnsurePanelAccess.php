<?php

declare(strict_types=1);

namespace PolyPanel\Http\Middleware;

use Closure;
use Illuminate\Http\Request;
use PolyPanel\PanelRegistry;
use Symfony\Component\HttpFoundation\Response;

/**
 * Enforces built-in panel authentication (when `Panel::login()` is enabled)
 * and checks the panel's `canAccess` callback before allowing access.
 */
class EnsurePanelAccess
{
    public function __construct(private readonly PanelRegistry $panels) {}

    public function handle(Request $request, Closure $next, string $panelId): Response
    {
        $panel = $this->panels->get($panelId);

        if ($panel->hasLogin() && $request->user() === null) {
            if ($request->expectsJson()) {
                abort(401);
            }

            return redirect()->guest($panel->url('login'));
        }

        if (! $panel->allowsAccess($request->user())) {
            abort(403);
        }

        $request->attributes->set('polypanel.panel', $panel);

        return $next($request);
    }
}
