<?php

declare(strict_types=1);

namespace PolyPanel\Forms;

use Illuminate\Support\Str;
use PolyPanel\Engine\Dynamic\FieldRbac;
use PolyPanel\Infolists\Infolist;
use PolyPanel\Tables\Table;

/**
 * Applies `Field::permissions()` of a code-defined form to everything that shows or writes its
 * fields: the form itself, tables, infolists, record payloads, and submitted values.
 *
 * Dynamic modules get the same rules from `FieldRbac`, which works on stored JSON schemas.
 */
final class FieldAccess
{
    /** The form as the viewer sees it: hidden fields removed, uneditable ones read-only. */
    public readonly Form $form;

    /** @var array<string, true> Fields, and relations they set, the viewer can't see. */
    private array $hidden = [];

    /** @var array<string, Field> Leaf fields the viewer can't edit, hidden ones included. */
    private array $protected = [];

    /**
     * @param  array<int, string>  $roles
     */
    public function __construct(Form $form, private readonly array $roles)
    {
        $this->form = $form->forRoles($roles);

        $visible = [];
        foreach ($this->form->flattenFields() as $field) {
            $visible[$field->getName()] = true;
        }

        foreach ($form->flattenFields() as $field) {
            $name = $field->getName();
            if (! isset($visible[$name])) {
                $this->hide($field);
            }
            if (! isset($visible[$name]) || ! $field->isEditableBy($roles)) {
                $this->protected[$name] = $field;
            }
        }
    }

    private function hide(Field $field): void
    {
        $name = $field->getName();
        $this->hidden[$name] = true;
        if ($field instanceof Select && $field->getPivotRelation() !== null) {
            $this->hidden[$field->getPivotRelation()] = true;
        }
    }

    /**
     * Whether `$path`, a field, column, or dotted relation column, shows a field the viewer
     * can't see. `category.name` is hidden along with `category_id`.
     */
    public function hides(?string $path): bool
    {
        if ($path === null || $this->hidden === []) {
            return false;
        }
        if (isset($this->hidden[$path])) {
            return true;
        }
        if (! str_contains($path, '.')) {
            return false;
        }

        $relation = explode('.', $path, 2)[0];

        return isset($this->hidden[$relation]) || isset($this->hidden[Str::snake($relation).'_id']);
    }

    /**
     * Whether the viewer may write `$name`. Names that aren't fields of the form have no
     * permissions of their own.
     */
    public function canEdit(string $name): bool
    {
        return ! isset($this->protected[$name]);
    }

    public function table(Table $table): Table
    {
        return $table->without(fn (string $path): bool => $this->hides($path));
    }

    /**
     * @param  array<string, mixed>  $record
     * @return array<string, mixed>
     */
    public function redact(array $record): array
    {
        return array_diff_key($record, $this->hidden);
    }

    /**
     * `$input` without values for fields the viewer can't edit.
     *
     * @param  array<string, mixed>  $input
     * @return array<string, mixed>
     */
    public function editable(array $input): array
    {
        return array_diff_key($input, $this->protected);
    }

    /**
     * Defaults that apply on create to the fields the viewer can't fill in.
     *
     * @return array<string, mixed>
     */
    public function protectedDefaults(): array
    {
        $defaults = [];
        foreach ($this->protected as $name => $field) {
            if ($field->hasDefault()) {
                $defaults[$name] = $field->getDefault();
            }
        }

        return $defaults;
    }

    /**
     * Filters a serialized form, such as a compiled one.
     *
     * @param  array<string, mixed>  $schema
     * @return array<string, mixed>
     */
    public function formSchema(array $schema): array
    {
        $schema = FieldRbac::filterForm($schema, $this->roles);
        $schema['fields'] = $this->filterNodes($schema['fields']);

        return $schema;
    }

    /**
     * Filters a serialized table, such as a compiled one, and the forms of its actions.
     *
     * @param  array<string, mixed>  $schema
     * @return array<string, mixed>
     */
    public function tableSchema(array $schema): array
    {
        $schema['columns'] = array_values(array_filter(
            $schema['columns'] ?? [],
            fn (array $column): bool => ! $this->hides($column['name'] ?? null),
        ));
        $schema['filters'] = array_values(array_filter(
            $schema['filters'] ?? [],
            fn (array $filter): bool => ! $this->hides($filter['column'] ?? $filter['name'] ?? null),
        ));
        foreach (['actions', 'bulkActions', 'headerActions'] as $scope) {
            $schema[$scope] = $this->actionSchemas($schema[$scope] ?? []);
        }

        return $schema;
    }

    /**
     * @param  array<int, array<string, mixed>>  $actions
     * @return array<int, array<string, mixed>>
     */
    public function actionSchemas(array $actions): array
    {
        return array_map(function (array $action): array {
            if (is_array($action['form'] ?? null)) {
                $action['form'] = FieldRbac::filterForm($action['form'], $this->roles);
            }

            return $action;
        }, $actions);
    }

    /**
     * Filters a serialized infolist. Entries can have permissions of their own as well.
     *
     * @param  array<string, mixed>  $schema
     * @return array<string, mixed>
     */
    public function infolistSchema(array $schema): array
    {
        $schema['fields'] = $this->filterNodes($schema['fields'] ?? []);

        return $schema;
    }

    /**
     * Hides the fields behind infolist entries the viewer can't see.
     */
    public function withInfolist(?Infolist $infolist): static
    {
        if ($infolist === null) {
            return $this;
        }

        $access = clone $this;
        $entries = Form::make()->schema($infolist->getEntries());
        $visible = array_map(
            static fn (Field $entry): string => $entry->getName(),
            $entries->forRoles($this->roles)->flattenFields(),
        );
        foreach ($entries->flattenFields() as $entry) {
            if (! in_array($entry->getName(), $visible, true)) {
                $access->hide($entry);
            }
        }

        return $access;
    }

    /**
     * @param  array<int, mixed>  $nodes
     * @return array<int, array<string, mixed>>
     */
    private function filterNodes(array $nodes): array
    {
        $kept = [];
        foreach ($nodes as $node) {
            if (! is_array($node) || ! FieldRbac::canView($node, $this->roles)) {
                continue;
            }
            if (FieldRbac::isLayout($node)) {
                $node['schema'] = $this->filterNodes($node['schema'] ?? []);
            } elseif ($this->hides($node['name'] ?? null)) {
                continue;
            }
            $kept[] = $node;
        }

        return $kept;
    }
}
