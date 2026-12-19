import { router, useForm, usePage } from '@inertiajs/react';
import { Hourglass, Plus, Wallet } from 'lucide-react';
import { useState } from 'react';

import { formatDate } from '@/components/activity-list';
import { DataTable, SearchFilter, SelectFilter, visitListing, type TableState } from '@/components/data-table';
import { Field } from '@/components/field';
import { selectClass } from '@/components/library/visibility-fields';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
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
type Vendor = { key: string; label: string };

const url = '/app/transactions';

export default function Transactions({
    transactions,
    filters,
    balance,
    pending,
    currencies,
    vendors,
    statuses,
    groups,
    table,
}: {
    transactions: Paginated<Row>;
    filters: Filters;
    balance: number;
    pending: number;
    currencies: Currency[];
    vendors: Vendor[];
    statuses: Option<TransactionStatus>[];
    groups: Option<TransactionGroup>[];
    table: TableState;
}) {
    const { currency } = usePage<SharedProps>().props;
    const money = useMoney();
    const [depositing, setDepositing] = useState(false);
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
                    <div className="flex flex-wrap items-center gap-3">
                        {currencies.length > 1 && (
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
                        )}
                        {vendors.length > 0 && (
                            <Button onClick={() => setDepositing(true)}>
                                <Plus /> Add funds
                            </Button>
                        )}
                    </div>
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

            {depositing && <DepositDialog vendors={vendors} onClose={() => setDepositing(false)} />}
        </WorkspaceLayout>
    );
}

function DepositDialog({ vendors, onClose }: { vendors: Vendor[]; onClose: () => void }) {
    const form = useForm({ amount: '', vendor: vendors[0]?.key ?? '' });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        form.post('/app/deposits', { preserveScroll: true });
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>Add funds</DialogTitle>
                        <DialogDescription>
                            You'll finish paying on the provider's page. Your balance updates once they confirm the
                            payment.
                        </DialogDescription>
                    </DialogHeader>
                    <Field label="Amount" htmlFor="amount" error={form.errors.amount}>
                        <Input
                            id="amount"
                            inputMode="decimal"
                            placeholder="0.00"
                            value={form.data.amount}
                            onChange={(event) => form.setData('amount', event.target.value)}
                            required
                        />
                    </Field>
                    {vendors.length > 1 && (
                        <Field label="Pay with" htmlFor="vendor" error={form.errors.vendor}>
                            <select
                                id="vendor"
                                className={selectClass}
                                value={form.data.vendor}
                                onChange={(event) => form.setData('vendor', event.target.value)}
                            >
                                {vendors.map((vendor) => (
                                    <option key={vendor.key} value={vendor.key}>
                                        {vendor.label}
                                    </option>
                                ))}
                            </select>
                        </Field>
                    )}
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" disabled={form.processing}>
                            Continue to payment
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}
