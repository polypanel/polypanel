<?php

return [
    'engine' => [
        /*
         * Storage driver for compiled JSON schemas: 'cache', 'database', or 'array'.
         */
        'driver' => env('POLYPANEL_SCHEMA_DRIVER', 'cache'),

        /*
         * Database table used when `driver` is 'database'.
         */
        'table' => env('POLYPANEL_SCHEMA_TABLE', 'polypanel_schemas'),

        /*
         * Optional database connection name (null = default connection).
         */
        'connection' => env('POLYPANEL_SCHEMA_CONNECTION', null),

        /*
         * Cache key prefix used when `driver` is 'cache'.
         */
        'cache_prefix' => 'polypanel.schemas.',

        /*
         * Optional directory of declarative `*.json` schemas scanned by `polypanel:compile`.
         */
        'json_path' => base_path('schemas'),
    ],
];
