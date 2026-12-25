<?php

declare(strict_types=1);

namespace PolyPanel\Console;

use Illuminate\Console\Command;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\File;
use Illuminate\Support\Facades\Schema;
use PolyPanel\Engine\Dynamic\DeclarativeLogic;
use PolyPanel\Engine\Dynamic\SchemaValidatorNormalizer;
use PolyPanel\Engine\SchemaEngine;
use PolyPanel\Engine\SchemaRecord;
use PolyPanel\Support\Str;

/**
 * Ejects a dynamic module from `SchemaEngine` into native Laravel PHP code:
 * - Database Migration (`database/migrations/..._create_{table}_table.php`)
 * - Eloquent Model (`app/Models/{Model}.php`)
 * - PolyPanel Resource (`app/PolyPanel/Resources/{Model}Resource.php`)
 * - Optional `--migrate-data` transactional copy from `dynamic_records`
 */
class EjectCommand extends Command
{
    protected $signature = 'polypanel:eject
        {schema_key : The stored schema_key to eject into native code}
        {--name= : Custom Eloquent model class name (e.g. SupplierEvaluation)}
        {--table= : Custom SQL table name (e.g. supplier_evaluations)}
        {--force : Overwrite existing generated files}
        {--migrate-data : Copy existing records from dynamic_records into the target SQL table}';

    protected $description = 'Eject a dynamic PolyPanel module into a native Laravel Migration, Eloquent Model, and PolyPanel Resource';

    public function handle(SchemaEngine $engine): int
    {
        $key = trim((string) $this->argument('schema_key'));
        $record = $engine->get($key);
        if ($record === null) {
            $this->error("Schema [{$key}] was not found in SchemaEngine.");

            return self::FAILURE;
        }

        $customName = $this->option('name');
        $customTable = $this->option('table');
        $force = (bool) $this->option('force');

        $artifacts = self::generateArtifacts(
            $record,
            is_string($customName) && trim($customName) !== '' ? trim($customName) : null,
            is_string($customTable) && trim($customTable) !== '' ? trim($customTable) : null,
        );

        $modelName = $artifacts['model'];
        $tableName = $artifacts['table'];

        $migrationPath = database_path('migrations/'.date('Y_m_d_His')."_create_{$tableName}_table.php");
        $modelPath = app_path("Models/{$modelName}.php");
        $resourcePath = app_path("PolyPanel/Resources/{$modelName}Resource.php");

        foreach ([
            [$migrationPath, $artifacts['migration'], 'Migration'],
            [$modelPath, $artifacts['modelCode'], 'Model'],
            [$resourcePath, $artifacts['resourceCode'], 'Resource'],
        ] as [$path, $code, $label]) {
            File::ensureDirectoryExists(dirname($path));
            if (File::exists($path) && ! $force) {
                $this->line("Skipped existing {$label}: {$path}");

                continue;
            }
            File::put($path, $code);
            $this->info("Created {$label}: {$path}");
        }

        if ((bool) $this->option('migrate-data')) {
            if (! Schema::hasTable($tableName)) {
                $this->warn("Table [{$tableName}] does not exist yet. Run `php artisan migrate` first, then re-run with --migrate-data.");

                return self::SUCCESS;
            }

            $copied = self::migrateDynamicData($record, $tableName);
            $this->info("Migrated {$copied} record(s) from dynamic_records into [{$tableName}].");
        }

        return self::SUCCESS;
    }

    /**
     * Pure code generator transforming a dynamic `SchemaRecord` into native Laravel PHP files.
     *
     * @return array{model: string, table: string, migration: string, modelCode: string, resourceCode: string}
     */
    public static function generateArtifacts(
        SchemaRecord $record,
        ?string $modelName = null,
        ?string $tableName = null,
    ): array {
        $schema = $record->schema;
        $slug = (string) ($schema['resource']['slug'] ?? str_replace('_', '-', $record->key));
        $table = $tableName ?? str_replace(['-', '.'], '_', $record->key);
        $model = $modelName ?? self::studly(Str::singular($table));
        $softDeletes = (bool) ($schema['resource']['softDeletes'] ?? true);

        $normalizer = new SchemaValidatorNormalizer();
        $fields = $normalizer->flattenFormFields($schema);

        $migrationCols = [];
        $fillable = [];
        $casts = [];
        $formLines = [];

        foreach ($fields as $field) {
            $name = trim((string) ($field['name'] ?? ''));
            if ($name === '' || in_array($name, ['id', 'created_at', 'updated_at', 'deleted_at'], true)) {
                continue;
            }
            $kind = (string) ($field['kind'] ?? 'text');
            $required = (bool) ($field['required'] ?? false);
            $indexed = (bool) ($field['indexed'] ?? false);
            $label = addslashes((string) ($field['label'] ?? Str::headline($name)));

            $fillable[] = "'{$name}'";

            $colDef = match ($kind) {
                'textarea', 'rich_editor', 'markdown_editor', 'code_editor' => "\$table->text('{$name}')",
                'number', 'slider' => "\$table->double('{$name}')",
                'toggle', 'checkbox' => "\$table->boolean('{$name}')->default(false)",
                'date' => "\$table->date('{$name}')",
                'date_time' => "\$table->dateTime('{$name}')",
                'time' => "\$table->time('{$name}')",
                'tags_input', 'key_value', 'checkbox_list', 'repeater', 'builder' => "\$table->json('{$name}')",
                default => "\$table->string('{$name}')",
            };
            if (! $required && ! in_array($kind, ['toggle', 'checkbox'], true)) {
                $colDef .= '->nullable()';
            }
            if ($indexed) {
                $colDef .= '->index()';
            }
            $migrationCols[] = "            {$colDef};";

            match ($kind) {
                'toggle', 'checkbox' => $casts[] = "        '{$name}' => 'boolean',",
                'number', 'slider' => $casts[] = "        '{$name}' => 'float',",
                'tags_input', 'key_value', 'checkbox_list', 'repeater', 'builder' => $casts[] = "        '{$name}' => 'array',",
                'date' => $casts[] = "        '{$name}' => 'date',",
                'date_time' => $casts[] = "        '{$name}' => 'datetime',",
                default => null,
            };

            $fieldExpr = match ($kind) {
                'email' => "TextInput::make('{$name}')->label('{$label}')->email()",
                'password' => "TextInput::make('{$name}')->label('{$label}')->password()",
                'number', 'slider' => "TextInput::make('{$name}')->label('{$label}')->numeric()",
                'textarea' => "Textarea::make('{$name}')->label('{$label}')",
                'select' => "Select::make('{$name}')->label('{$label}')",
                'toggle' => "Toggle::make('{$name}')->label('{$label}')",
                'checkbox' => "Checkbox::make('{$name}')->label('{$label}')",
                'date' => "DatePicker::make('{$name}')->label('{$label}')",
                'date_time' => "DateTimePicker::make('{$name}')->label('{$label}')",
                'rich_editor' => "RichEditor::make('{$name}')->label('{$label}')",
                'markdown_editor' => "MarkdownEditor::make('{$name}')->label('{$label}')",
                'tags_input' => "TagsInput::make('{$name}')->label('{$label}')",
                'color_picker' => "ColorPicker::make('{$name}')->label('{$label}')",
                'file_upload' => "FileUpload::make('{$name}')->label('{$label}')",
                default => "TextInput::make('{$name}')->label('{$label}')",
            };
            if ($required) {
                $fieldExpr .= '->required()';
            }
            $formLines[] = "            {$fieldExpr},";
        }

        $tableCols = [];
        foreach (($schema['table']['columns'] ?? []) as $col) {
            if (! is_array($col)) {
                continue;
            }
            $name = trim((string) ($col['name'] ?? ''));
            if ($name === '') {
                continue;
            }
            $label = addslashes((string) ($col['label'] ?? Str::headline($name)));
            $fmt = is_array($col['format'] ?? null) ? ($col['format']['type'] ?? 'text') : 'text';
            $colExpr = match ($fmt) {
                'boolean' => "BooleanColumn::make('{$name}')->label('{$label}')",
                'image' => "ImageColumn::make('{$name}')->label('{$label}')",
                'badge' => "TextColumn::make('{$name}')->label('{$label}')->badge()",
                'money' => "TextColumn::make('{$name}')->label('{$label}')->money('".addslashes((string) ($col['format']['currency'] ?? 'USD'))."')",
                'date' => "TextColumn::make('{$name}')->label('{$label}')->date()",
                'date_time' => "TextColumn::make('{$name}')->label('{$label}')->dateTime()",
                default => "TextColumn::make('{$name}')->label('{$label}')",
            };
            if (($col['sortable'] ?? false) === true) {
                $colExpr .= '->sortable()';
            }
            if (($col['searchable'] ?? false) === true) {
                $colExpr .= '->searchable()';
            }
            $tableCols[] = "            {$colExpr},";
        }

        $softDeleteMigrationLine = $softDeletes ? "\n            \$table->softDeletes();" : '';
        $colsBlock = implode("\n", $migrationCols);
        $migration = <<<PHP
<?php

declare(strict_types=1);

use Illuminate\\Database\\Migrations\\Migration;
use Illuminate\\Database\\Schema\\Blueprint;
use Illuminate\\Support\\Facades\\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('{$table}', function (Blueprint \$table): void {
            \$table->id();
{$colsBlock}{$softDeleteMigrationLine}
            \$table->timestamps();
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('{$table}');
    }
};

PHP;

        $softDeleteImport = $softDeletes ? "use Illuminate\\Database\\Eloquent\\SoftDeletes;\n" : '';
        $softDeleteTrait = $softDeletes ? "    use SoftDeletes;\n\n" : '';
        $fillableList = implode(', ', $fillable);
        $castsBlock = $casts !== [] ? "\n".implode("\n", $casts)."\n    " : '';
        $modelCode = <<<PHP
<?php

declare(strict_types=1);

namespace App\\Models;

use Illuminate\\Database\\Eloquent\\Model;
{$softDeleteImport}
class {$model} extends Model
{
{$softDeleteTrait}    protected \$table = '{$table}';

    protected \$fillable = [{$fillableList}];

    protected \$casts = [{$castsBlock}];
}

PHP;

        $resLabel = addslashes((string) ($schema['resource']['label'] ?? $model));
        $resPlural = addslashes((string) ($schema['resource']['pluralLabel'] ?? Str::headline($table)));
        $formBlock = implode("\n", $formLines);
        $tableBlock = implode("\n", $tableCols);

        $resourceCode = <<<PHP
<?php

declare(strict_types=1);

namespace App\\PolyPanel\\Resources;

use App\\Models\\{$model};
use PolyPanel\\Forms\\Checkbox;
use PolyPanel\\Forms\\ColorPicker;
use PolyPanel\\Forms\\DatePicker;
use PolyPanel\\Forms\\DateTimePicker;
use PolyPanel\\Forms\\FileUpload;
use PolyPanel\\Forms\\Form;
use PolyPanel\\Forms\\MarkdownEditor;
use PolyPanel\\Forms\\RichEditor;
use PolyPanel\\Forms\\Select;
use PolyPanel\\Forms\\TagsInput;
use PolyPanel\\Forms\\Textarea;
use PolyPanel\\Forms\\TextInput;
use PolyPanel\\Forms\\Toggle;
use PolyPanel\\Resource;
use PolyPanel\\Tables\\BooleanColumn;
use PolyPanel\\Tables\\ImageColumn;
use PolyPanel\\Tables\\Table;
use PolyPanel\\Tables\\TextColumn;

class {$model}Resource extends Resource
{
    protected static string \$model = {$model}::class;

    public function slug(): string
    {
        return '{$slug}';
    }

    public function label(): string
    {
        return '{$resLabel}';
    }

    public function pluralLabel(): string
    {
        return '{$resPlural}';
    }

    public function form(Form \$form): Form
    {
        return \$form->columns(2)->schema([
{$formBlock}
        ]);
    }

    public function table(Table \$table): Table
    {
        return \$table->searchable()->columns([
{$tableBlock}
        ]);
    }
}

PHP;

        return [
            'model' => $model,
            'table' => $table,
            'migration' => $migration,
            'modelCode' => $modelCode,
            'resourceCode' => $resourceCode,
        ];
    }

    /**
     * Copy all records for `$record->key` from `dynamic_records` into `$tableName` inside a transaction,
     * applying declarative `upcast` rules and `computed` fields automatically.
     */
    public static function migrateDynamicData(SchemaRecord $record, string $tableName): int
    {
        $normalizer = new SchemaValidatorNormalizer();
        $allowedFields = [];
        foreach ($normalizer->flattenFormFields($record->schema) as $field) {
            $name = trim((string) ($field['name'] ?? ''));
            if ($name !== '') {
                $allowedFields[$name] = (string) ($field['kind'] ?? 'text');
            }
        }

        $rows = DB::table('dynamic_records')
            ->where('schema_key', $record->key)
            ->orderBy('id')
            ->get();

        $copied = 0;
        DB::transaction(static function () use ($rows, $record, $tableName, $allowedFields, &$copied): void {
            foreach ($rows as $row) {
                $payload = is_string($row->payload) ? json_decode($row->payload, true) : $row->payload;
                $data = is_array($payload) ? $payload : [];
                $storedVer = (int) $row->schema_version;

                if ($storedVer < $record->version) {
                    $data = DeclarativeLogic::upcastPayload($record->schema, $data, $storedVer);
                }
                $data = DeclarativeLogic::applyComputedFields($record->schema, $data);

                $insert = [];
                foreach ($allowedFields as $col => $kind) {
                    if (! array_key_exists($col, $data)) {
                        continue;
                    }
                    $val = $data[$col];
                    if (is_array($val)) {
                        $val = json_encode($val, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
                    }
                    $insert[$col] = $val;
                }
                $insert['created_at'] = $row->created_at ?? now();
                $insert['updated_at'] = $row->updated_at ?? now();
                if ((bool) ($record->schema['resource']['softDeletes'] ?? true)) {
                    $insert['deleted_at'] = $row->deleted_at;
                }

                DB::table($tableName)->insert($insert);
                $copied++;
            }
        });

        return $copied;
    }

    private static function studly(string $value): string
    {
        $parts = preg_split('/[^a-zA-Z0-9]+/', $value) ?: [];
        $out = '';
        foreach ($parts as $part) {
            if ($part !== '') {
                $out .= ucfirst(strtolower($part));
            }
        }

        return $out !== '' ? $out : 'EjectedModel';
    }
}
