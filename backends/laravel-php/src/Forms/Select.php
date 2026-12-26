<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

use Closure;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Support\Facades\DB;
use Illuminate\Validation\Rule;
use PolyPanel\Tenancy\TenantContext;

/**
 * Dropdown select field with static, Eloquent relationship, remote-search,
 * inline create-option modal, and many-to-many pivot support.
 */
class Select extends Field
{
    /** @var array<int, array{value: string, label: string}> */
    private array $options = [];

    private bool $numericOptions = false;

    private bool $searchable = false;

    private bool $multiple = false;

    private bool $remote = false;

    private bool $preload = true;

    private ?string $relationshipTable = null;

    private ?string $relationshipModel = null;

    private string $relationshipTitleColumn = 'name';

    private string $relationshipKeyColumn = 'id';

    private ?string $pivotRelation = null;

    private ?Form $createOptionForm = null;

    public static function make(string $name): static
    {
        return new static($name, 'select');
    }

    /**
     * @param  array<string|int, string>  $options
     */
    public function options(array $options): static
    {
        $this->options = [];
        $allNumeric = $options !== [];

        foreach ($options as $value => $label) {
            if (! is_int($value)) {
                $allNumeric = false;
            }
            $this->options[] = [
                'value' => (string) $value,
                'label' => (string) $label,
            ];
        }

        $this->numericOptions = $allNumeric;

        return $this;
    }

    /**
     * Binds options to an Eloquent model class or database table.
     */
    public function relationship(string $tableOrModel, string $titleColumn = 'name', string $keyColumn = 'id'): static
    {
        if (is_subclass_of($tableOrModel, Model::class)) {
            $this->relationshipModel = $tableOrModel;
            $this->relationshipTable = (new $tableOrModel())->getTable();
        } else {
            $this->relationshipTable = $tableOrModel;
        }
        $this->relationshipTitleColumn = $titleColumn;
        $this->relationshipKeyColumn = $keyColumn;
        $this->searchable = true;

        return $this;
    }

    public function preload(bool $preload = true): static
    {
        $this->preload = $preload;
        $this->remote = ! $preload;

        return $this;
    }

    public function remote(bool $remote = true): static
    {
        $this->remote = $remote;
        $this->preload = ! $remote;
        $this->searchable = true;

        return $this;
    }

    /**
     * Syncs a multiple select against an Eloquent `BelongsToMany` relation name on the resource model.
     */
    public function pivot(string $relationName): static
    {
        $this->pivotRelation = $relationName;
        $this->multiple = true;

        return $this;
    }

    public function getPivotRelation(): ?string
    {
        return $this->pivotRelation;
    }

    public function hasRelationship(): bool
    {
        return $this->relationshipTable !== null;
    }

    public function getRelationshipTable(): ?string
    {
        return $this->relationshipTable;
    }

    public function getRelationshipModel(): ?string
    {
        return $this->relationshipModel;
    }

    public function getRelationshipTitleColumn(): string
    {
        return $this->relationshipTitleColumn;
    }

    public function getRelationshipKeyColumn(): string
    {
        return $this->relationshipKeyColumn;
    }

    /**
     * @param  array<int, Field>|Form  $form
     */
    public function createOptionForm(array|Form $form): static
    {
        $this->createOptionForm = $form instanceof Form ? $form : Form::make()->schema($form);

        return $this;
    }

    public function getCreateOptionForm(): ?Form
    {
        return $this->createOptionForm;
    }

    /**
     * Searches related rows for remote option lookup.
     *
     * @return array<int, array{value: string, label: string}>
     */
    public function searchRelationshipOptions(string $search = '', int $limit = 50): array
    {
        if ($this->relationshipTable === null) {
            return $this->options;
        }

        $query = DB::table($this->relationshipTable)
            ->select([$this->relationshipKeyColumn, $this->relationshipTitleColumn])
            ->orderBy($this->relationshipTitleColumn);
        app(TenantContext::class)->scope($query, $this->relationshipTable);

        if (trim($search) !== '') {
            $query->where($this->relationshipTitleColumn, 'like', '%'.trim($search).'%');
        }

        $rows = $query->limit($limit)->get();
        $out = [];
        foreach ($rows as $row) {
            $key = $row->{$this->relationshipKeyColumn};
            $title = $row->{$this->relationshipTitleColumn};
            $out[] = [
                'value' => (string) $key,
                'label' => (string) $title,
            ];
        }

        return $out;
    }

    /**
     * @return array<int, array{value: string, label: string}>
     */
    public function getOptions(): array
    {
        if ($this->relationshipTable !== null && $this->preload) {
            return $this->searchRelationshipOptions('', 200);
        }

        return $this->options;
    }

    public function searchable(bool $searchable = true): static
    {
        $this->searchable = $searchable;

        return $this;
    }

    public function multiple(bool $multiple = true): static
    {
        $this->multiple = $multiple;

        return $this;
    }

    public function isMultiple(): bool
    {
        return $this->multiple;
    }

    public function getDefault(): mixed
    {
        if ($this->hasDefault) {
            return $this->default;
        }

        return $this->multiple ? [] : '';
    }

    protected function kindValidationRules(): array
    {
        $tenant = app(TenantContext::class);
        $scoped = $this->relationshipTable !== null && $tenant->scopes($this->relationshipTable);

        if ($this->multiple) {
            return $scoped ? ['array', $this->ownedByTenantRule($tenant, $this->relationshipTable)] : ['array'];
        }

        if ($this->relationshipTable !== null) {
            $exists = Rule::exists($this->relationshipTable, $this->relationshipKeyColumn);

            return [$scoped ? $exists->where((string) $tenant->ownershipColumn(), $tenant->id()) : $exists];
        }

        $values = array_map(static fn (array $opt): string => $opt['value'], $this->options);
        if ($values !== []) {
            return [Rule::in($values)];
        }

        return [];
    }

    /**
     * Rejects a list with a row of another tenant.
     */
    private function ownedByTenantRule(TenantContext $tenant, string $table): Closure
    {
        return function (string $attribute, mixed $value, Closure $fail) use ($tenant, $table): void {
            $ids = is_array($value) ? array_unique(array_filter($value, is_scalar(...))) : [];
            $owned = $tenant->scope(DB::table($table), $table)->whereIn($this->relationshipKeyColumn, $ids)->count();
            if ($owned !== count($ids)) {
                $fail('validation.exists')->translate();
            }
        };
    }

    public function toArray(): array
    {
        $resolvedOptions = $this->getOptions();
        $data = parent::toArray();
        $data['options'] = $resolvedOptions;
        $data['numericOptions'] = $this->relationshipTable !== null ? true : $this->numericOptions;

        if ($this->searchable) {
            $data['searchable'] = true;
        }
        if ($this->multiple) {
            $data['multiple'] = true;
        }
        if ($this->remote) {
            $data['remote'] = true;
        }
        if ($this->createOptionForm !== null) {
            $data['createOptionForm'] = $this->createOptionForm->toSchema();
        }

        return $data;
    }
}
