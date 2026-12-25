<?php

declare(strict_types=1);

namespace PolyPanel\Http\Controllers;

use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Inertia\Inertia;
use Inertia\Response;
use PolyPanel\Engine\Dynamic\DeclarativeLogic;
use PolyPanel\Engine\Dynamic\DynamicModuleResolver;
use PolyPanel\Engine\Dynamic\DynamicRecordStore;
use PolyPanel\Engine\Dynamic\SchemaValidatorNormalizer;
use PolyPanel\Engine\SchemaRecord;
use PolyPanel\Panel;
use PolyPanel\Support\Str;

/**
 * Serves any published dynamic schema in `SchemaEngine` as a live CRUD module
 * using the exact same `@polypanel/react` Inertia pages as traditional resources.
 */
class DynamicResourceController
{
    public function __construct(
        private readonly DynamicRecordStore $store,
        private readonly SchemaValidatorNormalizer $normalizer,
    ) {}

    public function index(Request $request, Panel $panel, SchemaRecord $schema): Response
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        $filtersInput = $request->input('filters', []);
        if (! is_array($filtersInput)) {
            $filtersInput = [];
        }

        $softDeletes = (bool) ($schema->schema['resource']['softDeletes'] ?? true);
        $trashed = $softDeletes && (($filtersInput['trashed'] ?? '') === 'only');

        $search = trim((string) $request->input('search', ''));
        $sort = (string) $request->input('sort', 'id');
        $direction = strtolower((string) $request->input('direction', 'desc')) === 'asc' ? 'asc' : 'desc';
        $perPage = (int) $request->input('per_page', 10);
        $page = (int) $request->input('page', 1);

        $records = $this->store->paginate($schema, [
            'search' => $search,
            'sort' => $sort,
            'direction' => $direction,
            'per_page' => $perPage,
            'page' => $page,
            'filters' => $filtersInput,
        ]);

        $tableSchema = $this->tableSchema($schema, $softDeletes);

        return Inertia::render('PolyPanel/ListRecords', [
            'panel' => $panel->toProps($request, $slug),
            'resource' => $this->resourceProps($panel, $schema, $trashed),
            'table' => $tableSchema,
            'records' => $records,
            'summaries' => (object) [],
            'indicators' => [],
            'query' => [
                'search' => $search,
                'sort' => $sort,
                'direction' => $direction,
                'perPage' => $records['per_page'],
                'filters' => (object) array_filter($filtersInput, static fn (mixed $v): bool => is_string($v) && $v !== ''),
            ],
        ]);
    }

    public function create(Request $request, Panel $panel, SchemaRecord $schema): Response
    {
        $slug = DynamicModuleResolver::slugFor($schema);

        return Inertia::render('PolyPanel/CreateRecord', [
            'panel' => $panel->toProps($request, $slug),
            'resource' => $this->resourceProps($panel, $schema),
            'form' => $this->hydrateFormRelations($schema->schema['form'] ?? ['columns' => 1, 'fields' => []]),
            'record' => $this->normalizer->defaults($schema->schema),
        ]);
    }

    public function store(Request $request, Panel $panel, SchemaRecord $schema): RedirectResponse
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        $payload = $this->normalizer->validateAndNormalize($schema, $request->all(), isUpdate: false);

        $this->store->create($schema, $payload);
        $this->flash($request, 'success', "{$this->label($schema)} created.");

        return redirect()->to($panel->url($slug));
    }

    public function show(Request $request, Panel $panel, SchemaRecord $schema, string $recordId): Response
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        $record = $this->store->find($schema->key, $recordId, withTrashed: true, schema: $schema);
        if ($record === null) {
            abort(404);
        }

        $infolist = is_array($schema->schema['infolist'] ?? null)
            ? $schema->schema['infolist']
            : $this->mirrorFormToInfolist($schema->schema['form'] ?? ['columns' => 1, 'fields' => []]);

        return Inertia::render('PolyPanel/ViewRecord', [
            'panel' => $panel->toProps($request, $slug),
            'resource' => $this->resourceProps($panel, $schema, ($record['_can']['trashed'] ?? false) === true),
            'infolist' => $infolist,
            'record' => $record,
            'recordTitle' => $this->recordTitle($schema, $record),
            'recordUrl' => $panel->url($slug, (string) $record['id']),
            'actions' => DeclarativeLogic::workflowActionSchemas($schema->schema),
            'hiddenActions' => $record['_hiddenActions'] ?? [],
        ]);
    }

    public function edit(Request $request, Panel $panel, SchemaRecord $schema, string $recordId): Response
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        $record = $this->store->find($schema->key, $recordId, withTrashed: false, schema: $schema);
        if ($record === null) {
            abort(404);
        }

        foreach ($this->normalizer->flattenFormFields($schema->schema) as $field) {
            if (($field['kind'] ?? null) === 'password' && isset($field['name'])) {
                $record[(string) $field['name']] = '';
            }
        }

        return Inertia::render('PolyPanel/EditRecord', [
            'panel' => $panel->toProps($request, $slug),
            'resource' => $this->resourceProps($panel, $schema),
            'form' => $this->hydrateFormRelations($schema->schema['form'] ?? ['columns' => 1, 'fields' => []]),
            'record' => $record,
            'recordTitle' => $this->recordTitle($schema, $record),
            'recordUrl' => $panel->url($slug, (string) $record['id']),
        ]);
    }

    public function update(Request $request, Panel $panel, SchemaRecord $schema, string $recordId): RedirectResponse
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        $existing = $this->store->find($schema->key, $recordId, withTrashed: false, schema: $schema);
        if ($existing === null) {
            abort(404);
        }

        $payload = $this->normalizer->validateAndNormalize($schema, $request->all(), isUpdate: true, existingPayload: $existing);
        $this->store->update($schema, $recordId, $payload);
        $this->flash($request, 'success', "{$this->label($schema)} saved.");

        return redirect()->to($panel->url($slug));
    }

    public function destroy(Request $request, Panel $panel, SchemaRecord $schema, string $recordId): RedirectResponse
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        $softDeletes = (bool) ($schema->schema['resource']['softDeletes'] ?? true);

        if (! $this->store->delete($schema->key, $recordId, $softDeletes)) {
            abort(404);
        }

        $this->flash($request, 'success', "{$this->label($schema)} deleted.");

        return redirect()->to($panel->url($slug));
    }

    public function bulkDestroy(Request $request, Panel $panel, SchemaRecord $schema): RedirectResponse
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        $ids = $request->input('ids', []);
        $softDeletes = (bool) ($schema->schema['resource']['softDeletes'] ?? true);

        if (is_array($ids) && $ids !== []) {
            $deleted = $this->store->bulkDelete($schema->key, $ids, $softDeletes);
            $this->flash($request, 'success', "Deleted {$deleted} records.");
        }

        return redirect()->to($panel->url($slug));
    }

    public function restore(Request $request, Panel $panel, SchemaRecord $schema, string $recordId): RedirectResponse
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        if (! $this->store->restore($schema->key, $recordId)) {
            abort(404);
        }

        $this->flash($request, 'success', "{$this->label($schema)} restored.");

        return redirect()->to($panel->url($slug));
    }

    public function forceDestroy(Request $request, Panel $panel, SchemaRecord $schema, string $recordId): RedirectResponse
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        if (! $this->store->forceDelete($schema->key, $recordId)) {
            abort(404);
        }

        $this->flash($request, 'success', "{$this->label($schema)} permanently deleted.");

        return redirect()->to($panel->url($slug));
    }

    public function runAction(Request $request, Panel $panel, SchemaRecord $schema, string $scope, string $actionName): RedirectResponse
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        if ($scope !== 'record') {
            abort(404);
        }

        $recordId = $request->input('_record');
        if ($recordId === null || $recordId === '') {
            abort(422, 'Missing _record key.');
        }

        $record = $this->store->find($schema->key, (string) $recordId, withTrashed: false, schema: $schema);
        if ($record === null) {
            abort(404);
        }

        // Strip runtime metadata before persisting transition payload.
        $cleanPayload = array_filter(
            $record,
            static fn (string $k): bool => ! in_array($k, ['id', '_schema_version', 'created_at', 'updated_at', 'deleted_at', '_can', '_hiddenActions'], true),
            ARRAY_FILTER_USE_KEY,
        );

        $result = DeclarativeLogic::applyTransition($schema->schema, $cleanPayload, $actionName);
        if (! $result['ok']) {
            abort(422, $result['error'] ?? 'Illegal workflow transition.');
        }

        $this->store->update($schema, (string) $recordId, $result['payload'] ?? $cleanPayload);
        $this->flash($request, 'success', ($result['label'] ?? $actionName).' completed.');

        return redirect()->to($panel->url($slug));
    }

    /**
     * @param  array<string, mixed>  $form
     * @return array<string, mixed>
     */
    private function hydrateFormRelations(array $form): array
    {
        $hydrate = function (array $fields) use (&$hydrate): array {
            $out = [];
            foreach ($fields as $field) {
                if (! is_array($field)) {
                    continue;
                }
                if (isset($field['schema']) && is_array($field['schema'])) {
                    $field['schema'] = $hydrate($field['schema']);
                }
                if (isset($field['relation']) && is_array($field['relation'])) {
                    $field['options'] = $this->store->resolveRelationOptions($field['relation']);
                }
                $out[] = $field;
            }

            return $out;
        };

        $form['fields'] = $hydrate(is_array($form['fields'] ?? null) ? $form['fields'] : []);

        return $form;
    }

    /**
     * @return array<string, mixed>
     */
    private function resourceProps(Panel $panel, SchemaRecord $schema, bool $trashed = false): array
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        $softDeletes = (bool) ($schema->schema['resource']['softDeletes'] ?? true);

        return [
            'slug' => $slug,
            'label' => $this->label($schema),
            'pluralLabel' => $this->pluralLabel($schema),
            'primaryKey' => 'id',
            'url' => $panel->url($slug),
            'canView' => true,
            'canCreate' => true,
            'canReorder' => false,
            'canRestore' => $trashed && $softDeletes,
            'canForceDelete' => $trashed && $softDeletes,
            'trashed' => $trashed,
            'softDeletes' => $softDeletes,
            'canEdit' => ! $trashed,
            'canDelete' => ! $trashed,
            'simple' => (bool) ($schema->schema['resource']['simple'] ?? false),
        ];
    }

    /**
     * @return array<string, mixed>
     */
    private function tableSchema(SchemaRecord $schema, bool $softDeletes): array
    {
        $table = is_array($schema->schema['table'] ?? null) ? $schema->schema['table'] : [];
        $filters = is_array($table['filters'] ?? null) ? $table['filters'] : [];
        $hasTrashedFilter = false;
        foreach ($filters as $filter) {
            if (is_array($filter) && ($filter['name'] ?? null) === 'trashed') {
                $hasTrashedFilter = true;
                break;
            }
        }
        if ($softDeletes && ! $hasTrashedFilter) {
            $filters[] = [
                'name' => 'trashed',
                'column' => 'deleted_at',
                'label' => 'Deleted records',
                'type' => 'select',
                'placeholder' => 'Without deleted',
                'options' => [
                    ['value' => 'with', 'label' => 'With deleted'],
                    ['value' => 'only', 'label' => 'Only deleted'],
                ],
            ];
        }

        return [
            'columns' => $table['columns'] ?? [],
            'filters' => $filters,
            'searchable' => (bool) ($table['searchable'] ?? false),
            'perPageOptions' => $table['perPageOptions'] ?? [10, 25, 50],
            'bulkDelete' => (bool) ($table['bulkDelete'] ?? true),
            'striped' => (bool) ($table['striped'] ?? false),
            'exportable' => false,
            'reorderColumn' => null,
            'actions' => DeclarativeLogic::workflowActionSchemas($schema->schema),
            'bulkActions' => [],
            'headerActions' => [],
        ];
    }

    /**
     * @param  array<string, mixed>  $form
     * @return array<string, mixed>
     */
    private function mirrorFormToInfolist(array $form): array
    {
        $mirror = function (array $fields) use (&$mirror): array {
            $out = [];
            foreach ($fields as $field) {
                if (! is_array($field)) {
                    continue;
                }
                $kind = (string) ($field['kind'] ?? '');
                if ($kind === 'password' || $kind === 'hidden') {
                    continue;
                }
                if (isset($field['schema']) && is_array($field['schema'])) {
                    $field['schema'] = $mirror($field['schema']);
                    $out[] = $field;

                    continue;
                }
                $format = match ($kind) {
                    'toggle', 'checkbox' => ['type' => 'boolean'],
                    'date' => ['type' => 'date'],
                    'date_time' => ['type' => 'date_time'],
                    default => ['type' => 'text'],
                };
                $field['kind'] = 'entry';
                $field['entry'] = ['format' => $format, 'copyable' => false];
                $out[] = $field;
            }

            return $out;
        };

        return [
            'columns' => $form['columns'] ?? 1,
            'fields' => $mirror(is_array($form['fields'] ?? null) ? $form['fields'] : []),
        ];
    }

    private function label(SchemaRecord $schema): string
    {
        $label = $schema->schema['resource']['label'] ?? null;

        return is_string($label) && $label !== '' ? $label : Str::headline(Str::singular(DynamicModuleResolver::slugFor($schema)));
    }

    private function pluralLabel(SchemaRecord $schema): string
    {
        $label = $schema->schema['resource']['pluralLabel'] ?? null;

        return is_string($label) && $label !== '' ? $label : Str::headline(DynamicModuleResolver::slugFor($schema));
    }

    /**
     * @param  array<string, mixed>  $record
     */
    private function recordTitle(SchemaRecord $schema, array $record): ?string
    {
        $attr = $schema->schema['resource']['recordTitleAttribute'] ?? null;
        if (is_string($attr) && isset($record[$attr])) {
            return (string) $record[$attr];
        }

        return null;
    }

    private function flash(Request $request, string $type, string $message): void
    {
        if ($request->hasSession()) {
            $request->session()->flash('polypanel', [
                'type' => $type,
                'message' => $message,
            ]);
        }
    }
}
