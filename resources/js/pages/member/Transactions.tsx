import { router, usePage } from '@inertiajs/react';
import { Hourglass, Wallet } from 'lucide-react';

import { formatDate } from '@/components/activity-list';
import { DataTable, SearchFilter, SelectFilter, visitListing, type TableState } from '@/components/data-table';
import { selectClass } from '@/components/library/visibility-fields';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { useMoney } from '@/lib/money';
import type { Currency, Paginated, SharedProps, TransactionGroup, TransactionStatus } from '@/types';

interface Row {
    id: number;
    reference: string;
    description: string;
    amount: number;
    balance_after: number | null;
    transaction_group: TransactionGroup;
    group_label: string;
    status: TransactionStatus;
    status_label: string;
    created_at: string;
}

interface Filters {
    search: string | null;
    status: TransactionStatus | null;
    group: TransactionGroup | null;
    [key: string]: string | null;
}

type Option<T> = { value: T; label: string };

const url = '/app/transactions';

export default function Transactions({
    transactions,
    filters,
    balance,
    pending,
    currencies,
    statuses,
    groups,
    table,
}: {
    transactions: Paginated<Row>;
    filters: Filters;
    balance: number;
    pending: number;
    currencies: Currency[];
    statuses: Option<TransactionStatus>[];
    groups: Option<TransactionGroup>[];
    table: TableState;
}) {
    const { currency } = usePage<SharedProps>().props;
    const money = useMoney();
    const set = (key: keyof Filters, value: string | null) => visitListing(url, { ...filters, [key]: value }, table);
    const label = <T extends string>(options: Option<T>[], value: T) =>
        options.find((option) => option.value === value)?.label ?? value;

    function chooseCurrency(id: string) {
        router.put('/app/currency', { currency_id: id ? Number(id) : null }, { preserveScroll: true });
    }

    return (
        <WorkspaceLayout title="Transactions">
            <PageHeader
                title="Transactions"
                description="Every credit and debit on your account. Amounts awaiting review don't count toward your balance until they are confirmed."
                actions={
                    currencies.length > 1 && (
                        <label className="flex items-center gap-2 text-sm text-muted-foreground">
                            Show amounts in
                            <select
                                aria-label="Display currency"
                                className={selectClass}
                                value={currency.id ?? ''}
                                onChange={(event) => chooseCurrency(event.target.value)}
                            >
                                {currencies.map((option) => (
                                    <option key={option.code} value={option.id ?? ''}>
                                        {option.code} ({option.symbol})
                                    </option>
                                ))}
                            </select>
                        </label>
                    )
                }
            />

            <div className="grid gap-4 sm:grid-cols-2">
                <Card>
                    <CardContent className="flex items-center gap-3">
                        <Wallet className="size-5 text-muted-foreground" />
                        <div>
                            <p className="text-sm text-muted-foreground">Balance</p>
                            <p className="text-2xl font-semibold">{money(balance)}</p>
                        </div>
                    </CardContent>
                </Card>
                <Card>
                    <CardContent className="flex items-center gap-3">
                        <Hourglass className="size-5 text-muted-foreground" />
                        <div>
                            <p className="text-sm text-muted-foreground">Awaiting review</p>
                            <p className="text-2xl font-semibold">{pending.toLocaleString()}</p>
                        </div>
                    </CardContent>
                </Card>
            </div>

            <DataTable
                table={table}
                page={transactions}
                url={url}
                filters={filters}
                subject="transactions"
                dateLabel="Date"
                empty="No transactions yet."
                toolbar={
                    <>
                        <SearchFilter
                            value={filters.search}
                            placeholder="Reference or description"
                            onSearch={(value) => set('search', value)}
                        />
                        <SelectFilter
                            label="Status"
                            value={filters.status}
                            options={statuses.map((status) => [status.value, status.label])}
                            onChange={(value) => set('status', value)}
                        />
                        <SelectFilter
                            label="Type"
                            value={filters.group}
                            options={groups.map((group) => [group.value, group.label])}
                            onChange={(value) => set('group', value)}
                        />
                    </>
                }
                activeFilters={[
                    ...(filters.search ? [{ key: 'search', label: 'Search', value: filters.search }] : []),
                    ...(filters.status
                        ? [{ key: 'status', label: 'Status', value: label(statuses, filters.status) }]
                        : []),
                    ...(filters.group ? [{ key: 'group', label: 'Type', value: label(groups, filters.group) }] : []),
                ]}
                cell={(row, column) => {
                    switch (column) {
                        case 'reference':
                            return <span className="font-mono text-xs">{row.reference}</span>;
                        case 'description':
                            return row.description;
                        case 'amount':
                            return (
                                <span className={row.amount < 0 ? 'text-destructive' : 'text-emerald-600'}>
                                    {money(row.amount, { signed: true })}
                                </span>
                            );
                        case 'balance_after':
                            return row.balance_after === null ? (
                                <span className="text-muted-foreground">—</span>
                            ) : (
                                money(row.balance_after)
                            );
                        case 'transaction_group':
                            return row.group_label;
                        case 'status':
                            return (
                                <Badge variant={row.status === 'confirmed' ? 'secondary' : 'outline'}>
                                    {row.status_label}
                                </Badge>
                            );
                        case 'created_at':
                            return <span className="text-muted-foreground">{formatDate(row.created_at)}</span>;
                        default:
                            return null;
                    }
                }}
            />
        </WorkspaceLayout>
    );
}
