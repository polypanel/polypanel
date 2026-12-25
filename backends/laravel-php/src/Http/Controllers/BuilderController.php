<?php

declare(strict_types=1);

namespace PolyPanel\Http\Controllers;

use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Validation\ValidationException;
use Inertia\Inertia;
use Inertia\Response;
use PolyPanel\Engine\Compile\SchemaLintException;
use PolyPanel\Engine\Dynamic\DeclarativeLogic;
use PolyPanel\Engine\Dynamic\DynamicModuleResolver;
use PolyPanel\Engine\Dynamic\SchemaValidatorNormalizer;
use PolyPanel\Engine\SchemaEngine;
use PolyPanel\Engine\SchemaRecord;
use PolyPanel\Panel;
use PolyPanel\PanelRegistry;

/**
 * Visual Module Builder API & Studio controller for PolyPanel (Stage M3).
 *
 * Manages the safe lifecycle of builder-authored modules:
 * `Draft` -> `Live Sandbox Preview` -> `Publish` -> `Rollback` to any stored `schema_version`,
 * with mandatory server-side `SchemaLinter` enforcement on every mutation.
 */
class BuilderController
{
    public function __construct(
        private readonly PanelRegistry $registry,
        private readonly SchemaEngine $engine,
        private readonly SchemaValidatorNormalizer $normalizer,
    ) {}

    public function index(Request $request): Response
    {
        $panel = $this->resolvePanel($request);

        $modules = array_map(
            fn (SchemaRecord $record): array => $this->serializeModuleSummary($panel, $record),
            $this->engine->all(),
        );

        $codeTables = [];
        foreach ($panel->getResources() as $resource) {
            $codeTables[] = [
                'table' => $resource->tableName(),
                'label' => $resource->pluralLabel(),
                'primaryKey' => $resource->primaryKey(),
            ];
        }

        return Inertia::render('PolyPanel/ModuleBuilder', [
            'panel' => $panel->toProps($request, '__builder'),
            'builderUrl' => $panel->url('builder'),
            'modules' => $modules,
            'relationTables' => $codeTables,
        ]);
    }

    public function show(Request $request, string $schemaKey): JsonResponse
    {
        $panel = $this->resolvePanel($request);
        $latest = $this->engine->get($schemaKey);
        if ($latest === null) {
            abort(404);
        }

        $versions = array_map(
            static fn (SchemaRecord $v): array => [
                'version' => $v->version,
                'hash' => $v->hash,
                'source' => $v->source,
                'status' => $v->status,
            ],
            $this->engine->versions($schemaKey),
        );

        return response()->json([
            'module' => $this->serializeModuleSummary($panel, $latest),
            'schema' => $latest->schema,
            'versions' => $versions,
        ]);
    }

    public function store(Request $request): JsonResponse
    {
        $panel = $this->resolvePanel($request);

        $key = trim((string) $request->input('schema_key', ''));
        $schema = $request->input('schema');
        $status = (string) $request->input('status', 'draft');
        if (! in_array($status, ['draft', 'published'], true)) {
            $status = 'draft';
        }

        if ($key === '' || preg_match('/^[a-zA-Z0-9._-]+$/', $key) !== 1) {
            return response()->json([
                'message' => 'schema_key must contain only letters, digits, dots, underscores, or hyphens.',
                'errors' => ['schema_key' => ['Invalid schema_key format.']],
            ], 422);
        }

        if (! is_array($schema)) {
            return response()->json([
                'message' => 'schema must be a JSON object.',
                'errors' => ['schema' => ['schema must be a JSON object.']],
            ], 422);
        }

        $schema['schema_key'] = $key;

        try {
            $result = $this->engine->registerSchema($key, $schema, source: 'builder', status: $status);
        } catch (SchemaLintException $e) {
            return response()->json([
                'message' => $e->getMessage(),
                'errors' => ['schema' => $e->errors],
            ], 422);
        }

        return response()->json([
            'status' => $result['status'],
            'module' => $this->serializeModuleSummary($panel, $result['record']),
            'schema' => $result['record']->schema,
        ], $result['status'] === 'created' ? 201 : 200);
    }

    public function publish(Request $request, string $schemaKey): JsonResponse
    {
        $panel = $this->resolvePanel($request);
        $version = $request->input('version');
        $versionInt = is_numeric($version) ? (int) $version : null;

        try {
            $result = $this->engine->publish($schemaKey, $versionInt);
        } catch (SchemaLintException $e) {
            return response()->json([
                'message' => $e->getMessage(),
                'errors' => ['schema' => $e->errors],
            ], 422);
        }

        if ($result === null) {
            abort(404);
        }

        return response()->json([
            'status' => $result['status'],
            'module' => $this->serializeModuleSummary($panel, $result['record']),
            'schema' => $result['record']->schema,
        ]);
    }

    public function rollback(Request $request, string $schemaKey): JsonResponse
    {
        $panel = $this->resolvePanel($request);
        $targetVersion = (int) $request->input('version', 0);
        if ($targetVersion < 1) {
            return response()->json(['message' => 'version must be a positive integer.'], 422);
        }

        try {
            $result = $this->engine->rollback($schemaKey, $targetVersion);
        } catch (SchemaLintException $e) {
            return response()->json([
                'message' => $e->getMessage(),
                'errors' => ['schema' => $e->errors],
            ], 422);
        }

        if ($result === null) {
            abort(404);
        }

        return response()->json([
            'status' => $result['status'],
            'module' => $this->serializeModuleSummary($panel, $result['record']),
            'schema' => $result['record']->schema,
        ]);
    }

    public function preview(Request $request, string $schemaKey): JsonResponse
    {
        $this->resolvePanel($request);
        $schemaInput = $request->input('schema');
        $samplePayload = $request->input('payload', []);
        if (! is_array($samplePayload)) {
            $samplePayload = [];
        }

        if (is_array($schemaInput)) {
            $record = new SchemaRecord($schemaKey, 0, '', 'builder', 'draft', $schemaInput);
        } else {
            $record = $this->engine->get($schemaKey);
            if ($record === null) {
                abort(404);
            }
        }

        try {
            $normalized = $this->normalizer->validateAndNormalize($record, $samplePayload, isUpdate: false);
        } catch (ValidationException $e) {
            return response()->json([
                'valid' => false,
                'errors' => $e->errors(),
            ], 422);
        }

        $computed = DeclarativeLogic::applyComputedFields($record->schema, $normalized);

        return response()->json([
            'valid' => true,
            'normalized' => $normalized,
            'computed' => $computed,
            'workflowActions' => DeclarativeLogic::workflowActionSchemas($record->schema),
            'hiddenWorkflowActions' => DeclarativeLogic::hiddenWorkflowActions($record->schema, $computed),
        ]);
    }

    public function destroy(Request $request, string $schemaKey): JsonResponse
    {
        $this->resolvePanel($request);
        $existing = $this->engine->get($schemaKey);
        if ($existing === null) {
            abort(404);
        }

        $before = count($this->engine->versions($schemaKey));
        $this->engine->forget($schemaKey);
        if (count($this->engine->versions($schemaKey)) === $before) {
            abort(409, "Schema [{$schemaKey}] is shared by every tenant and can't be deleted from one.");
        }

        return response()->json(['deleted' => true, 'schema_key' => $schemaKey]);
    }

    /**
     * @return array<string, mixed>
     */
    private function serializeModuleSummary(Panel $panel, SchemaRecord $record): array
    {
        $slug = DynamicModuleResolver::slugFor($record);
        $res = is_array($record->schema['resource'] ?? null) ? $record->schema['resource'] : [];

        return [
            'key' => $record->key,
            'slug' => $slug,
            'label' => (string) ($res['label'] ?? $record->key),
            'pluralLabel' => (string) ($res['pluralLabel'] ?? $record->key),
            'version' => $record->version,
            'hash' => $record->hash,
            'source' => $record->source,
            'status' => $record->status,
            'liveUrl' => $record->status === 'published' ? $panel->url($slug) : null,
            'versionsCount' => count($this->engine->versions($record->key)),
        ];
    }

    private function resolvePanel(Request $request): Panel
    {
        $attr = $request->attributes->get('polypanel.panel');
        $panel = $attr instanceof Panel ? $attr : $this->registry->get(is_string($attr) ? $attr : '');
        if ($panel === null || ! $panel->hasBuilder()) {
            abort(404);
        }

        return $panel;
    }
}
