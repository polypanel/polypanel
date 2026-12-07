<?php

declare(strict_types=1);

namespace PolyPanel\Console;

use Illuminate\Console\Command;
use Illuminate\Support\Facades\File;
use Illuminate\Support\Str;

/**
 * Generates a new PolyPanel Resource class in `app/PolyPanel/Resources/`.
 */
class MakeResourceCommand extends Command
{
    protected $signature = 'make:polypanel-resource {name : The model/resource name (e.g. Product)} {--force : Overwrite if it already exists}';

    protected $description = 'Create a new PolyPanel resource class';

    public function handle(): int
    {
        $model = Str::studly((string) $this->argument('name'));
        $className = str_ends_with($model, 'Resource') ? $model : "{$model}Resource";
        $modelName = str_ends_with($model, 'Resource') ? substr($model, 0, -8) : $model;

        $dir = app_path('PolyPanel/Resources');
        File::ensureDirectoryExists($dir);

        $path = "{$dir}/{$className}.php";
        if (File::exists($path) && ! $this->option('force')) {
            $this->error("{$path} already exists. Pass --force to overwrite.");

            return self::FAILURE;
        }

        $stub = <<<PHP
<?php

declare(strict_types=1);

namespace App\\PolyPanel\\Resources;

use App\\Models\\{$modelName};
use PolyPanel\\Forms\\Form;
use PolyPanel\\Forms\\TextInput;
use PolyPanel\\Resource;
use PolyPanel\\Tables\\Table;
use PolyPanel\\Tables\\TextColumn;

class {$className} extends Resource
{
    public function model(): string
    {
        return {$modelName}::class;
    }

    public function form(Form \$form): Form
    {
        return \$form->columns(2)->schema([
            TextInput::make('name')->required()->maxLength(255),
        ]);
    }

    public function table(Table \$table): Table
    {
        return \$table
            ->columns([
                TextColumn::make('name')->searchable()->sortable(),
            ])
            ->defaultSort('id', true);
    }
}
PHP;

        File::put($path, $stub."\n");
        $this->info("Created {$path}");

        return self::SUCCESS;
    }
}
