<?php

declare(strict_types=1);

namespace PolyPanel\Tenancy;

/**
 * Storage isolation strategy for PolyPanel Multi-Tenancy.
 */
enum TenancyMode: string
{
    /**
     * All tenants share one database, isolated strictly by row-level `tenant_id` / ownership column.
     */
    case SingleDatabase = 'single_database';

    /**
     * Each tenant gets its own isolated database connection, switched per request/task
     * while the landlord connection holds central tenant registry & membership tables.
     */
    case MultiDatabase = 'multi_database';
}
