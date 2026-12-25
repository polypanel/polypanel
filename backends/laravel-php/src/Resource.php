<?php

declare(strict_types=1);

namespace PolyPanel;

use Illuminate\Contracts\Auth\Authenticatable;
use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\SoftDeletes;
use PolyPanel\Forms\Form;
use PolyPanel\Infolists\Infolist;
use PolyPanel\Support\Str;
use PolyPanel\Tables\Table;

/**
 * Base class for PolyPanel resources backed by an Eloquent model.
 */
abstract class Resource
{
    /**
     * @return class-string<Model>
     */
    abstract public function model(): string;

    public function form(Form $form): Form
    {
        return $form;
    }

    public function table(Table $table): Table
    {
        return $table;
    }

    public function infolist(Infolist $infolist): ?Infolist
    {
        return null;
    }

    public function tableName(): string
    {
        $modelClass = $this->model();

        return (new $modelClass())->getTable();
    }

    public function primaryKey(): string
    {
        $modelClass = $this->model();

        return (new $modelClass())->getKeyName();
    }

    public function slug(): string
    {
        return Str::slug($this->tableName());
    }

    public function pluralLabel(): string
    {
        return Str::headline($this->tableName());
    }

    public function label(): string
    {
        return Str::headline(Str::singular($this->tableName()));
    }

    public function navigationIcon(): string
    {
        return 'rectangle-stack';
    }

    public function navigationGroup(): ?string
    {
        return null;
    }

    /**
     * @return array{text: string, color: string, tooltip?: ?string}|null
     */
    public function navigationBadge(): ?array
    {
        return null;
    }

    public function recordTitleAttribute(): ?string
    {
        return null;
    }

    public function recordTitle(Model $record): ?string
    {
        $attribute = $this->recordTitleAttribute();
        if ($attribute === null) {
            return null;
        }

        $value = $record->getAttribute($attribute);

        return $value !== null ? (string) $value : null;
    }

    public function softDeletes(): bool
    {
        return in_array(SoftDeletes::class, class_uses_recursive($this->model()), true);
    }

    public function simple(): bool
    {
        return false;
    }

    /**
     * Relation managers rendered below the edit and view pages.
     *
     * @return array<int, \PolyPanel\RelationManagers\RelationManager|class-string<\PolyPanel\RelationManagers\RelationManager>>
     */
    public function relations(): array
    {
        return [];
    }

    /**
     * @return array<int, \PolyPanel\RelationManagers\RelationManager>
     */
    public function resolveRelationManagers(): array
    {
        $resolved = [];
        foreach ($this->relations() as $manager) {
            $resolved[] = is_string($manager) ? new $manager() : $manager;
        }

        return $resolved;
    }

    public function findRelationManager(string $name): ?\PolyPanel\RelationManagers\RelationManager
    {
        foreach ($this->resolveRelationManagers() as $manager) {
            if ($manager->getName() === $name || $manager->getRelationship() === $name) {
                return $manager;
            }
        }

        return null;
    }

    /**
     * Columns searched by the top-bar Global Search (`Ctrl+K` / `/`).
     * Defaults to `recordTitleAttribute()` when defined.
     *
     * @return array<int, string>
     */
    public function globallySearchableAttributes(): array
    {
        $title = $this->recordTitleAttribute();

        return $title !== null ? [$title] : [];
    }

    /**
     * Extra key/value details displayed under each global search result.
     *
     * @return array<string, string>
     */
    public function globalSearchDetails(Model $record): array
    {
        return [];
    }

    /**
     * Whether this resource's rows belong to the active tenant in Single-Database multi-tenancy mode.
     */
    public function scopedToTenant(): bool
    {
        return true;
    }

    /**
     * @return Builder<Model>
     */
    public function query(): Builder
    {
        $modelClass = $this->model();
        $query = $modelClass::query();

        if ($this->scopedToTenant() && function_exists('app') && app()->bound(\PolyPanel\Tenancy\TenantContext::class)) {
            /** @var \PolyPanel\Tenancy\TenantContext $tenant */
            $tenant = app(\PolyPanel\Tenancy\TenantContext::class);
            if ($tenant->isSingleDatabase() && $tenant->ownershipColumn() !== null) {
                $query->where($this->tableName().'.'.$tenant->ownershipColumn(), $tenant->id());
            }
        }

        return $query;
    }

    // --- Authorization hooks ---

    public function canViewAny(?Authenticatable $user): bool
    {
        return true;
    }

    public function canCreate(?Authenticatable $user): bool
    {
        return true;
    }

    public function canView(?Authenticatable $user, Model $record): bool
    {
        return true;
    }

    public function canEdit(?Authenticatable $user, Model $record): bool
    {
        return true;
    }

    public function canDelete(?Authenticatable $user, Model $record): bool
    {
        return true;
    }

    public function canRestore(?Authenticatable $user, Model $record): bool
    {
        return $this->softDeletes();
    }

    public function canForceDelete(?Authenticatable $user, Model $record): bool
    {
        return $this->softDeletes();
    }

    // --- Lifecycle hooks ---

    /**
     * @param  array<string, mixed>  $data
     * @return array<string, mixed>
     */
    public function mutateFormDataBeforeCreate(array $data): array
    {
        return $data;
    }

    /**
     * @param  array<string, mixed>  $data
     * @return array<string, mixed>
     */
    public function mutateFormDataBeforeSave(array $data, Model $record): array
    {
        return $data;
    }

    public function afterCreate(Model $record): void {}

    public function afterSave(Model $record): void {}

    public function beforeDelete(Model $record): void {}

    public function afterDelete(Model $record): void {}

    public function afterRestore(Model $record): void {}

    /**
     * Serializes the resource metadata into the `ResourceProps` contract.
     *
     * @return array<string, mixed>
     */
    public function toProps(
        Panel $panel,
        ?Authenticatable $user,
        ?Model $record = null,
        bool $trashed = false,
    ): array {
        $isTrashed = $record !== null && $this->softDeletes() && method_exists($record, 'trashed') && $record->trashed();

        return [
            'slug' => $this->slug(),
            'label' => $this->label(),
            'pluralLabel' => $this->pluralLabel(),
            'primaryKey' => $this->primaryKey(),
            'url' => $panel->url($this->slug()),
            'canView' => $record !== null ? $this->canView($user, $record) : true,
            'canCreate' => $this->canCreate($user),
            'canReorder' => false,
            'canRestore' => $record !== null ? ($isTrashed && $this->canRestore($user, $record)) : $this->softDeletes(),
            'canForceDelete' => $record !== null ? ($isTrashed && $this->canForceDelete($user, $record)) : $this->softDeletes(),
            'trashed' => $trashed || $isTrashed,
            'softDeletes' => $this->softDeletes(),
            'canEdit' => $record !== null ? (! $isTrashed && $this->canEdit($user, $record)) : true,
            'canDelete' => $record !== null ? (! $isTrashed && $this->canDelete($user, $record)) : true,
            'simple' => $this->simple(),
        ];
    }
}
