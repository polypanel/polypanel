<?php

declare(strict_types=1);

namespace PolyPanel\Console;

use Illuminate\Console\Command;
use Illuminate\Support\Facades\File;

/**
 * Generates the migration for the `polypanel_schemas` table used by DatabaseDriver.
 */
class SchemasTableCommand extends Command
{
    protected $signature = 'polypanel:schemas-table {--force : Overwrite existing migration if found}';

    protected $description = 'Create the migration for the PolyPanel compiled schemas table';

    public function handle(): int
    {
        $table = (string) config('polypanel.engine.table', 'polypanel_schemas');
        $migrationsDir = database_path('migrations');
        File::ensureDirectoryExists($migrationsDir);

        $existing = File::glob("{$migrationsDir}/*_create_{$table}_table.php");
        if ($existing !== [] && ! $this->option('force')) {
            $this->warn("Migration already exists: {$existing[0]}");

            return self::SUCCESS;
        }

        $filename = date('Y_m_d_His')."_create_{$table}_table.php";
        $path = "{$migrationsDir}/{$filename}";

        $stub = <<<PHP
<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('{$table}', function (Blueprint \$table): void {
            \$table->id();
            \$table->string('schema_key')->index();
            \$table->unsignedInteger('schema_version')->default(1);
            \$table->string('tenant_id')->nullable()->index();
            \$table->string('schema_hash', 64)->index();
            \$table->string('source', 32)->default('code')->index();
            \$table->string('status', 32)->default('published')->index();
            \$table->json('schema_json');
            \$table->timestamps();

            \$table->index(['schema_key', 'tenant_id', 'schema_version']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('{$table}');
    }
};
PHP;

        File::put($path, $stub."\n");
        $this->info("Created migration: {$path}");
        $this->line('Run `php artisan migrate` to create the table.');

        return self::SUCCESS;
    }
}
