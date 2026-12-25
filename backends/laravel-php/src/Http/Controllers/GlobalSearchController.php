<?php

declare(strict_types=1);

namespace PolyPanel\Http\Controllers;

use Illuminate\Database\Eloquent\Builder;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use PolyPanel\Forms\FieldAccess;
use PolyPanel\Forms\Form;
use PolyPanel\Panel;

/**
 * Handles top-bar Global Search (`GET /{panel}/search?q=...`) across all accessible resources.
 */
class GlobalSearchController
{
    public function index(Request $request): JsonResponse
    {
        /** @var Panel $panel */
        $panel = $request->attributes->get('polypanel.panel');
        $user = $request->user();
        $term = trim((string) $request->input('q', ''));

        if ($term === '') {
            return response()->json(['results' => []]);
        }

        $groups = [];
        foreach ($panel->getResources() as $resource) {
            if (! $resource->canViewAny($user)) {
                continue;
            }

            $access = new FieldAccess($resource->form(Form::make()), $panel->rolesFor($user));
            $attributes = array_values(array_filter(
                $resource->globallySearchableAttributes(),
                static fn (string $attribute): bool => ! $access->hides($attribute),
            ));
            if ($attributes === []) {
                continue;
            }

            $query = $resource->query();
            $eager = [];
            foreach ($attributes as $attr) {
                if (str_contains($attr, '.')) {
                    $eager[] = explode('.', $attr, 2)[0];
                }
            }
            if ($eager !== []) {
                $query->with(array_values(array_unique($eager)));
            }

            $query->where(function (Builder $builder) use ($attributes, $term): void {
                foreach ($attributes as $index => $attr) {
                    if (str_contains($attr, '.')) {
                        [$rel, $col] = explode('.', $attr, 2);
                        $method = $index === 0 ? 'whereHas' : 'orWhereHas';
                        $builder->{$method}($rel, static function (Builder $relQuery) use ($col, $term): void {
                            $relQuery->where($col, 'like', "%{$term}%");
                        });
                    } else {
                        $method = $index === 0 ? 'where' : 'orWhere';
                        $builder->{$method}($attr, 'like', "%{$term}%");
                    }
                }
            });

            $items = [];
            foreach ($query->limit(5)->get() as $record) {
                if (! $resource->canView($user, $record)) {
                    continue;
                }
                $key = (string) $record->getKey();
                $title = ($access->hides($resource->recordTitleAttribute()) ? null : $resource->recordTitle($record)) ?? "{$resource->label()} #{$key}";
                $items[] = [
                    'title' => $title,
                    'details' => $resource->globalSearchDetails($record),
                    'url' => $panel->url($resource->slug(), $key),
                ];
            }

            if ($items !== []) {
                $groups[] = [
                    'label' => $resource->pluralLabel(),
                    'icon' => $resource->navigationIcon(),
                    'url' => $panel->url($resource->slug()),
                    'items' => $items,
                ];
            }
        }

        return response()->json(['results' => $groups]);
    }
}
