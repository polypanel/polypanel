<?php

declare(strict_types=1);

namespace PolyPanel\Http\Controllers;

use Illuminate\Http\JsonResponse;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Inertia\Inertia;
use Inertia\Response;
use PolyPanel\Engine\Dynamic\DeclarativeLogic;
use PolyPanel\Engine\Dynamic\DynamicModuleResolver;
use PolyPanel\Engine\Dynamic\DynamicRecordStore;
use PolyPanel\Engine\Dynamic\FieldRbac;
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
    private const META_KEYS = [
        'id', '_schema_version', 'created_at', 'updated_at', 'deleted_at', '_can', '_hiddenActions',
    ];

    public function __construct(
        private readonly DynamicRecordStore $store,
        private readonly SchemaValidatorNormalizer $normalizer,
    ) {}

    public function index(Request $request, Panel $panel, SchemaRecord $schema): Response
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        $roles = $panel->rolesFor($request->user());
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

        // Searching, sorting, or filtering by a hidden field would reveal its values, so the query
        // only knows the columns and filters this viewer can see.
        $readSchema = FieldRbac::schemaForRead($schema, $roles);
        $sort = $this->store->resolveSort($readSchema, $sort);
        $filterNames = array_column($readSchema->schema['table']['filters'] ?? [], 'name');
        $filtersInput = array_intersect_key($filtersInput, array_flip([...$filterNames, 'trashed']));

        $records = $this->store->paginate($readSchema, [
            'search' => $search,
            'sort' => $sort,
            'direction' => $direction,
            'per_page' => $perPage,
            'page' => $page,
            'filters' => $filtersInput,
        ]);

        $records['data'] = array_map(
            static fn (array $row): array => FieldRbac::redactRecord($schema->schema, $row, $roles),
            $records['data'],
        );

        $tableSchema = FieldRbac::filterTable($this->tableSchema($schema, $softDeletes), $schema->schema, $roles);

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
        $roles = $panel->rolesFor($request->user());
        $rawForm = is_array($schema->schema['form'] ?? null) ? $schema->schema['form'] : ['columns' => 1, 'fields' => []];
        $form = FieldRbac::filterForm($this->hydrateFormRelations($rawForm), $roles);
        $defaults = FieldRbac::redactRecord($schema->schema, $this->normalizer->defaults($schema->schema), $roles);

        return Inertia::render('PolyPanel/CreateRecord', [
            'panel' => $panel->toProps($request, $slug),
            'resource' => $this->resourceProps($panel, $schema),
            'form' => $form,
            'record' => $defaults,
        ]);
    }

    public function store(Request $request, Panel $panel, SchemaRecord $schema): RedirectResponse
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        $roles = $panel->rolesFor($request->user());
        $writeSchema = FieldRbac::schemaForWrite($schema, $roles);
        $payload = $this->normalizer->validateAndNormalize($writeSchema, $request->all(), isUpdate: false);
        $payload = FieldRbac::mergeProtectedValues($schema->schema, $payload, null, $roles);

        $this->store->create($schema, $payload, actor: $this->actorFromRequest($request));
        $this->flash($request, 'success', "{$this->label($schema)} created.");

        return redirect()->to($panel->url($slug));
    }

    public function show(Request $request, Panel $panel, SchemaRecord $schema, string $recordId): Response
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        $roles = $panel->rolesFor($request->user());
        $record = $this->store->find($schema->key, $recordId, withTrashed: true, schema: $schema);
        if ($record === null) {
            abort(404);
        }

        $rawInfolist = is_array($schema->schema['infolist'] ?? null)
            ? $schema->schema['infolist']
            : $this->mirrorFormToInfolist($schema->schema['form'] ?? ['columns' => 1, 'fields' => []]);
        $infolist = FieldRbac::filterInfolist($rawInfolist, $schema->schema, $roles);
        $redactedRecord = FieldRbac::redactRecord($schema->schema, $record, $roles);

        return Inertia::render('PolyPanel/ViewRecord', [
            'panel' => $panel->toProps($request, $slug),
            'resource' => $this->resourceProps($panel, $schema, ($record['_can']['trashed'] ?? false) === true),
            'infolist' => $infolist,
            'record' => $redactedRecord,
            'recordTitle' => $this->recordTitle($schema, $redactedRecord),
            'recordUrl' => $panel->url($slug, (string) $record['id']),
            'actions' => DeclarativeLogic::workflowActionSchemas($schema->schema),
            'hiddenActions' => $record['_hiddenActions'] ?? [],
        ]);
    }

    public function edit(Request $request, Panel $panel, SchemaRecord $schema, string $recordId): Response
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        $roles = $panel->rolesFor($request->user());
        $record = $this->store->find($schema->key, $recordId, withTrashed: false, schema: $schema);
        if ($record === null) {
            abort(404);
        }

        foreach ($this->normalizer->flattenFormFields($schema->schema) as $field) {
            if (($field['kind'] ?? null) === 'password' && isset($field['name'])) {
                $record[(string) $field['name']] = '';
            }
        }

        $rawForm = is_array($schema->schema['form'] ?? null) ? $schema->schema['form'] : ['columns' => 1, 'fields' => []];
        $form = FieldRbac::filterForm($this->hydrateFormRelations($rawForm), $roles);
        $redactedRecord = FieldRbac::redactRecord($schema->schema, $record, $roles);

        return Inertia::render('PolyPanel/EditRecord', [
            'panel' => $panel->toProps($request, $slug),
            'resource' => $this->resourceProps($panel, $schema),
            'form' => $form,
            'record' => $redactedRecord,
            'recordTitle' => $this->recordTitle($schema, $redactedRecord),
            'recordUrl' => $panel->url($slug, (string) $record['id']),
        ]);
    }

    public function update(Request $request, Panel $panel, SchemaRecord $schema, string $recordId): RedirectResponse
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        $roles = $panel->rolesFor($request->user());
        $existing = $this->store->find($schema->key, $recordId, withTrashed: false, schema: $schema);
        if ($existing === null) {
            abort(404);
        }

        $cleanExisting = $this->stripMeta($existing);
        $writeSchema = FieldRbac::schemaForWrite($schema, $roles);
        $payload = $this->normalizer->validateAndNormalize($writeSchema, $request->all(), isUpdate: true, existingPayload: $cleanExisting);
        $payload = FieldRbac::mergeProtectedValues($schema->schema, $payload, $cleanExisting, $roles);

        $this->store->update($schema, $recordId, $payload, actor: $this->actorFromRequest($request));
        $this->flash($request, 'success', "{$this->label($schema)} saved.");

        return redirect()->to($panel->url($slug));
    }

    public function destroy(Request $request, Panel $panel, SchemaRecord $schema, string $recordId): RedirectResponse
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        $softDeletes = (bool) ($schema->schema['resource']['softDeletes'] ?? true);

        if (! $this->store->delete($schema->key, $recordId, $softDeletes, $this->actorFromRequest($request))) {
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
            $deleted = $this->store->bulkDelete($schema->key, $ids, $softDeletes, $this->actorFromRequest($request));
            $this->flash($request, 'success', "Deleted {$deleted} records.");
        }

        return redirect()->to($panel->url($slug));
    }

    public function restore(Request $request, Panel $panel, SchemaRecord $schema, string $recordId): RedirectResponse
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        if (! $this->store->restore($schema->key, $recordId, $this->actorFromRequest($request))) {
            abort(404);
        }

        $this->flash($request, 'success', "{$this->label($schema)} restored.");

        return redirect()->to($panel->url($slug));
    }

    public function forceDestroy(Request $request, Panel $panel, SchemaRecord $schema, string $recordId): RedirectResponse
    {
        $slug = DynamicModuleResolver::slugFor($schema);
        if (! $this->store->forceDelete($schema->key, $recordId, $this->actorFromRequest($request))) {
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

        $cleanPayload = $this->stripMeta($record);
        $result = DeclarativeLogic::applyTransition($schema->schema, $cleanPayload, $actionName);
        if (! $result['ok']) {
            abort(422, $result['error'] ?? 'Illegal workflow transition.');
        }

        $cleanAction = str_starts_with($actionName, 'workflow:') ? $actionName : "workflow:{$actionName}";
        $this->store->update(
            $schema,
            (string) $recordId,
            $result['payload'] ?? $cleanPayload,
            actor: $this->actorFromRequest($request),
            action: $cleanAction,
        );
        $this->flash($request, 'success', ($result['label'] ?? $actionName).' completed.');

        return redirect()->to($panel->url($slug));
    }

    public function revisions(Request $request, Panel $panel, SchemaRecord $schema, string $recordId): JsonResponse
    {
        $record = $this->store->find($schema->key, $recordId, withTrashed: true, schema: $schema);
        if ($record === null) {
            abort(404);
        }

        $roles = $panel->rolesFor($request->user());
        $revisions = FieldRbac::redactRevisions(
            $schema->schema,
            $this->store->revisions($schema->key, $recordId),
            $roles,
        );

        return response()->json([
            'record_id' => (int) $record['id'],
            'schema_key' => $schema->key,
            'revisions' => $revisions,
        ]);
    }

    public function restoreRevision(
        Request $request,
        Panel $panel,
        SchemaRecord $schema,
        string $recordId,
        string $revisionId,
    ): JsonResponse|RedirectResponse {
        $roles = $panel->rolesFor($request->user());
        $restored = $this->store->restoreRevision(
            $schema,
            $recordId,
            $revisionId,
            $roles,
            $this->actorFromRequest($request),
        );

        if ($restored === null) {
            abort(404);
        }

        if ($request->expectsJson() && ! $request->header('X-Inertia')) {
            return response()->json([
                'ok' => true,
                'record' => FieldRbac::redactRecord($schema->schema, $restored, $roles),
            ]);
        }

        $slug = DynamicModuleResolver::slugFor($schema);
        $this->flash($request, 'success', "{$this->label($schema)} reverted to revision #{$revisionId}.");

        return redirect()->to($panel->url($slug, (string) $recordId));
    }

    /**
     * @param  array<string, mixed>  $record
     * @return array<string, mixed>
     */
    private function stripMeta(array $record): array
    {
        return array_filter(
            $record,
            static fn (string $k): bool => ! in_array($k, self::META_KEYS, true),
            ARRAY_FILTER_USE_KEY,
        );
    }

    /**
     * @return array{id: string|null, name: string|null}|null
     */
    private function actorFromRequest(Request $request): ?array
    {
        $user = $request->user();
        if ($user === null) {
            return null;
        }

        $id = method_exists($user, 'getAuthIdentifier')
            ? $user->getAuthIdentifier()
            : ($user->id ?? null);
        $name = data_get($user, 'name') ?? data_get($user, 'email');

        return [
            'id' => $id !== null ? (string) $id : null,
            'name' => is_string($name) && $name !== '' ? $name : null,
        ];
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
