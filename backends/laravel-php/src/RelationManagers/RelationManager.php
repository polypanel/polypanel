<?php

declare(strict_types=1);

namespace PolyPanel\RelationManagers;

use Closure;
use Illuminate\Contracts\Auth\Authenticatable;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsToMany;
use Illuminate\Database\Eloquent\Relations\Relation;
use PolyPanel\Forms\FieldAccess;
use PolyPanel\Forms\Form;
use PolyPanel\Panel;
use PolyPanel\Resource;
use PolyPanel\Support\Str;
use PolyPanel\Tables\Table;

/**
 * Manages an owner record's `HasMany` or `BelongsToMany` related records
 * directly from the owner's edit and view pages.
 */
class RelationManager
{
    protected string $relationship;

    protected ?string $title = null;

    protected ?string $label = null;

    protected string $recordTitleAttribute = 'name';

    protected bool $canCreate = true;

    protected bool $canEdit = true;

    protected bool $canDelete = true;

    protected bool $canAttach = false;

    protected bool $canDetach = false;

    private ?Closure $formBuilder = null;

    private ?Closure $tableBuilder = null;

    public function __construct(string $relationship = '')
    {
        $this->relationship = $relationship;
    }

    public static function make(string $relationship): static
    {
        return new static($relationship);
    }

    public function getRelationship(): string
    {
        return $this->relationship;
    }

    public function getName(): string
    {
        return Str::slug($this->relationship);
    }

    public function title(string $title): static
    {
        $this->title = $title;

        return $this;
    }

    public function getTitle(): string
    {
        return $this->title ?? Str::headline($this->relationship);
    }

    public function label(string $label): static
    {
        $this->label = $label;

        return $this;
    }

    public function getLabel(): string
    {
        return $this->label ?? Str::headline(Str::singular($this->relationship));
    }

    public function recordTitleAttribute(string $attribute): static
    {
        $this->recordTitleAttribute = $attribute;

        return $this;
    }

    public function getRecordTitleAttribute(): string
    {
        return $this->recordTitleAttribute;
    }

    public function canCreate(bool $allowed = true): static
    {
        $this->canCreate = $allowed;

        return $this;
    }

    public function allowsCreate(?Authenticatable $user, Model $owner): bool
    {
        return $this->canCreate;
    }

    public function canEdit(bool $allowed = true): static
    {
        $this->canEdit = $allowed;

        return $this;
    }

    public function allowsEdit(?Authenticatable $user, Model $owner, Model $related): bool
    {
        return $this->canEdit;
    }

    public function canDelete(bool $allowed = true): static
    {
        $this->canDelete = $allowed;

        return $this;
    }

    public function allowsDelete(?Authenticatable $user, Model $owner, Model $related): bool
    {
        return $this->canDelete;
    }

    public function attachable(bool $allowed = true): static
    {
        $this->canAttach = $allowed;
        $this->canDetach = $allowed;

        return $this;
    }

    public function allowsAttach(?Authenticatable $user, Model $owner): bool
    {
        return $this->canAttach;
    }

    public function allowsDetach(?Authenticatable $user, Model $owner, Model $related): bool
    {
        return $this->canDetach;
    }

    /**
     * @param  Closure(Form): Form  $callback
     */
    public function formUsing(Closure $callback): static
    {
        $this->formBuilder = $callback;

        return $this;
    }

    /**
     * @param  Closure(Table): Table  $callback
     */
    public function tableUsing(Closure $callback): static
    {
        $this->tableBuilder = $callback;

        return $this;
    }

    public function form(Form $form): Form
    {
        if ($this->formBuilder !== null) {
            return ($this->formBuilder)($form);
        }

        return $form;
    }

    public function table(Table $table): Table
    {
        if ($this->tableBuilder !== null) {
            return ($this->tableBuilder)($table);
        }

        return $table;
    }

    /**
     * Resolves the Eloquent relation instance on `$owner`.
     *
     * @return Relation<Model, Model, mixed>
     */
    public function resolveRelation(Model $owner): Relation
    {
        $method = $this->relationship;
        if (! method_exists($owner, $method)) {
            abort(404, "Relationship [{$method}] does not exist on model.");
        }

        return $owner->{$method}();
    }

    /**
     * Serializes into the `RelationManagerSchema` contract in `types.ts`.
     *
     * @return array<string, mixed>
     */
    public function toSchema(Panel $panel, Resource $ownerResource, Model $owner, ?Authenticatable $user): array
    {
        $relation = $this->resolveRelation($owner);
        $relatedModel = $relation->getRelated();
        $isPivot = $relation instanceof BelongsToMany;

        $access = new FieldAccess($this->form(Form::make()), $panel->rolesFor($user));
        $form = $access->form;
        $table = $access->table($this->table(Table::make()));

        return [
            'name' => $this->getName(),
            'title' => $this->getTitle(),
            'label' => $this->getLabel(),
            'primaryKey' => $relatedModel->getKeyName(),
            'url' => $panel->url($ownerResource->slug(), (string) $owner->getKey(), 'relations', $this->getName()),
            'canCreate' => $this->allowsCreate($user, $owner),
            'pivot' => $isPivot,
            'canAttach' => $isPivot && ($this->canAttach || $this->allowsAttach($user, $owner)),
            'form' => $form->toSchema(),
            'editForm' => $form->toSchema(),
            'defaults' => $form->defaults(),
            'table' => $access->tableSchema($table->toSchema(false)),
        ];
    }
}
