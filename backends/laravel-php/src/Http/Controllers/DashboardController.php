<?php

declare(strict_types=1);

namespace PolyPanel\Http\Controllers;

use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Inertia\Inertia;
use Inertia\Response;
use PolyPanel\Panel;

class DashboardController
{
    public function index(Request $request): Response
    {
        /** @var Panel $panel */
        $panel = $request->attributes->get('polypanel.panel');

        $widgets = [];
        foreach ($panel->getWidgets() as $index => $widget) {
            $widgets[] = $widget->resolve($index);
        }

        return Inertia::render('PolyPanel/Dashboard', [
            'panel' => $panel->toProps($request),
            'widgets' => $widgets,
            'filters' => null,
        ]);
    }

    public function widget(Request $request, int $widget): JsonResponse
    {
        /** @var Panel $panel */
        $panel = $request->attributes->get('polypanel.panel');
        $widgets = $panel->getWidgets();

        if (! isset($widgets[$widget])) {
            abort(404);
        }

        return response()->json($widgets[$widget]->resolve($widget));
    }
}
