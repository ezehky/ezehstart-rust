import { useForm, usePage } from '@inertiajs/react';
import { Banknote, Hourglass, ListOrdered, Scale } from 'lucide-react';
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
import { Textarea } from '@/components/ui/textarea';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { useMoney } from '@/lib/money';
import { covers, type Paginated, type SharedProps, type TransactionGroup, type TransactionStatus } from '@/types';

interface Row {
    id: number;
    reference: string;
    user: { id: number; name: string; email: string } | null;
    description: string;
    amount: number;
    transaction_group: TransactionGroup;
    group_label: string;
    via: string;
    status: TransactionStatus;
    status_label: string;
    is_pending: boolean;
    /** Minor units still refundable, or null when the row can't be refunded. */
    refundable: number | null;
    created_at: string;
}

interface Filters {
    search: string | null;
    status: TransactionStatus | null;
    group: TransactionGroup | null;
    [key: string]: string | null;
}

type Option<T> = { value: T; label: string };

const url = '/app-splash/transactions';

export default function Transactions({
    transactions,
    filters,
    metrics,
    statuses,
    groups,
    table,
}: {
    transactions: Paginated<Row>;
    filters: Filters;
    metrics: { queued: number; deposits: number; all: number };
    statuses: Option<TransactionStatus>[];
    groups: Option<TransactionGroup>[];
    table: TableState;
}) {
    const { gates } = usePage<SharedProps>().props.auth;
    const access = gates['finance.transactions'];
    const money = useMoney();
    const [settling, setSettling] = useState<Row | null>(null);
    const [adjusting, setAdjusting] = useState(false);
    const [refunding, setRefunding] = useState<Row | null>(null);
    const set = (key: keyof Filters, value: string | null) => visitListing(url, { ...filters, [key]: value }, table);
    const label = <T extends string>(options: Option<T>[], value: T) =>
        options.find((option) => option.value === value)?.label ?? value;

    return (
        <WorkspaceLayout title="Transactions">
            <PageHeader
                title="Transactions"
                description="Every movement of money, newest first. A balance is only ever the sum of these rows."
                actions={
                    covers(access, 'create') && (
                        <Button onClick={() => setAdjusting(true)}>
                            <Scale /> Manual adjustment
                        </Button>
                    )
                }
            />

            <div className="grid gap-4 sm:grid-cols-3">
                <Metric
                    icon={Hourglass}
                    label="Awaiting review"
                    value={metrics.queued.toLocaleString()}
                    onClick={() => set('status', 'queued')}
                />
                <Metric icon={Banknote} label="Deposits confirmed" value={money(metrics.deposits)} />
                <Metric icon={ListOrdered} label="All transactions" value={metrics.all.toLocaleString()} />
            </div>

            <DataTable
                table={table}
                page={transactions}
                url={url}
                filters={filters}
                subject="transactions"
                dateLabel="Date"
                empty="No transactions match."
                toolbar={
                    <>
                        <SearchFilter
                            value={filters.search}
                            placeholder="Reference, description or member"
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
                            return (
                                <div>
                                    <p className="font-mono text-xs">{row.reference}</p>
                                    <p className="text-xs text-muted-foreground">{row.description}</p>
                                </div>
                            );
                        case 'user':
                            return row.user ? (
                                <div>
                                    <p className="font-medium">{row.user.name}</p>
                                    <p className="text-xs text-muted-foreground">{row.user.email}</p>
                                </div>
                            ) : (
                                '—'
                            );
                        case 'amount':
                            return (
                                <span className={row.amount < 0 ? 'text-destructive' : 'text-emerald-600'}>
                                    {money(row.amount, { signed: true })}
                                </span>
                            );
                        case 'transaction_group':
                            return row.group_label;
                        case 'via':
                            return row.via;
                        case 'status':
                            return (
                                <div className="flex items-center gap-2">
                                    <Badge variant={row.status === 'confirmed' ? 'secondary' : 'outline'}>
                                        {row.status_label}
                                    </Badge>
                                    {row.is_pending && covers(access, 'modify') && (
                                        <Button size="sm" variant="outline" onClick={() => setSettling(row)}>
                                            Settle
                                        </Button>
                                    )}
                                    {row.refundable !== null && covers(access, 'create') && (
                                        <Button size="sm" variant="outline" onClick={() => setRefunding(row)}>
                                            Refund
                                        </Button>
                                    )}
                                </div>
                            );
                        case 'created_at':
                            return <span className="text-muted-foreground">{formatDate(row.created_at)}</span>;
                        default:
                            return null;
                    }
                }}
            />

            {settling && <SettleDialog transaction={settling} onClose={() => setSettling(null)} />}
            {adjusting && <AdjustmentDialog onClose={() => setAdjusting(false)} />}
            {refunding && <RefundDialog transaction={refunding} onClose={() => setRefunding(null)} />}
        </WorkspaceLayout>
    );
}

function Metric({
    icon: Icon,
    label,
    value,
    onClick,
}: {
    icon: typeof Banknote;
    label: string;
    value: string;
    onClick?: () => void;
}) {
    const body = (
        <CardContent className="flex items-center gap-3">
            <Icon className="size-5 text-muted-foreground" />
            <div className="text-left">
                <p className="text-sm text-muted-foreground">{label}</p>
                <p className="text-2xl font-semibold">{value}</p>
            </div>
        </CardContent>
    );

    return (
        <Card className={onClick ? 'transition-colors hover:bg-muted/50' : undefined}>
            {onClick ? (
                <button type="button" className="w-full" onClick={onClick}>
                    {body}
                </button>
            ) : (
                body
            )}
        </Card>
    );
}

function SettleDialog({ transaction, onClose }: { transaction: Row; onClose: () => void }) {
    const money = useMoney();
    const form = useForm<{ status: TransactionStatus; note: string }>({ status: 'confirmed', note: '' });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        form.post(`${url}/${transaction.id}/settlement`, { preserveScroll: true, onSuccess: onClose });
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>Settle {transaction.reference}</DialogTitle>
                        <DialogDescription>
                            {money(transaction.amount, { signed: true })} for {transaction.user?.name ?? 'a member'}.
                            Confirming counts it toward their balance; either way it can't be settled again.
                        </DialogDescription>
                    </DialogHeader>
                    <Field label="Decision" htmlFor="status" error={form.errors.status}>
                        <select
                            id="status"
                            className={selectClass}
                            value={form.data.status}
                            onChange={(event) => form.setData('status', event.target.value as TransactionStatus)}
                        >
                            <option value="confirmed">Confirm</option>
                            <option value="rejected">Reject</option>
                        </select>
                    </Field>
                    <Field label="Note for the activity log" htmlFor="note" error={form.errors.note}>
                        <Textarea
                            id="note"
                            maxLength={500}
                            value={form.data.note}
                            onChange={(event) => form.setData('note', event.target.value)}
                        />
                    </Field>
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button
                            type="submit"
                            variant={form.data.status === 'rejected' ? 'destructive' : 'default'}
                            disabled={form.processing}
                        >
                            {form.data.status === 'rejected' ? 'Reject' : 'Confirm'}
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}

function AdjustmentDialog({ onClose }: { onClose: () => void }) {
    const { currency } = usePage<SharedProps>().props;
    const form = useForm<{ user_id: string; transaction_type: 'credit' | 'debit'; amount: string; reason: string }>({
        user_id: '',
        transaction_type: 'credit',
        amount: '',
        reason: '',
    });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        form.transform((data) => ({ ...data, user_id: Number(data.user_id) }));
        form.post('/app-splash/transaction-adjustments', { preserveScroll: true, onSuccess: onClose });
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>Manual adjustment</DialogTitle>
                        <DialogDescription>
                            For correcting a mistake. It is recorded against your account with the reason, and a debit
                            can't take a member below zero.
                        </DialogDescription>
                    </DialogHeader>
                    <Field label="Member ID" htmlFor="user_id" error={form.errors.user_id}>
                        <Input
                            id="user_id"
                            inputMode="numeric"
                            value={form.data.user_id}
                            onChange={(event) => form.setData('user_id', event.target.value)}
                            required
                        />
                    </Field>
                    <div className="grid gap-4 sm:grid-cols-2">
                        <Field label="Direction" htmlFor="transaction_type" error={form.errors.transaction_type}>
                            <select
                                id="transaction_type"
                                className={selectClass}
                                value={form.data.transaction_type}
                                onChange={(event) =>
                                    form.setData('transaction_type', event.target.value as 'credit' | 'debit')
                                }
                            >
                                <option value="credit">Credit (add)</option>
                                <option value="debit">Debit (take away)</option>
                            </select>
                        </Field>
                        <Field label="Amount in the default currency" htmlFor="amount" error={form.errors.amount}>
                            <Input
                                id="amount"
                                inputMode="decimal"
                                placeholder="0.00"
                                value={form.data.amount}
                                onChange={(event) => form.setData('amount', event.target.value)}
                                required
                            />
                        </Field>
                    </div>
                    {currency.rate !== 100_000_000 && (
                        <p className="-mt-3 text-xs text-muted-foreground">
                            You are viewing amounts in {currency.code}; the amount here is entered in the ledger's own
                            currency.
                        </p>
                    )}
                    <Field label="Reason" htmlFor="reason" error={form.errors.reason}>
                        <Input
                            id="reason"
                            maxLength={255}
                            value={form.data.reason}
                            onChange={(event) => form.setData('reason', event.target.value)}
                            required
                        />
                    </Field>
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" disabled={form.processing}>
                            Record adjustment
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}

function RefundDialog({ transaction, onClose }: { transaction: Row; onClose: () => void }) {
    const money = useMoney();
    const left = transaction.refundable ?? 0;
    const form = useForm({ amount: (left / 100).toFixed(2), reason: '' });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        form.post(`${url}/${transaction.id}/refunds`, { preserveScroll: true, onSuccess: onClose });
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>Refund {transaction.reference}</DialogTitle>
                        <DialogDescription>
                            Up to {money(left)} can still be returned to {transaction.user?.name ?? 'the member'}. It
                            goes back through{' '}
                            {transaction.via === 'Bank transfer'
                                ? 'a bank transfer you make by hand'
                                : 'the provider that took it'}
                            , and a deposit's refund comes out of their balance.
                        </DialogDescription>
                    </DialogHeader>
                    <Field label="Amount in the default currency" htmlFor="refund_amount" error={form.errors.amount}>
                        <Input
                            id="refund_amount"
                            inputMode="decimal"
                            value={form.data.amount}
                            onChange={(event) => form.setData('amount', event.target.value)}
                            required
                        />
                    </Field>
                    <Field label="Reason" htmlFor="refund_reason" error={form.errors.reason}>
                        <Input
                            id="refund_reason"
                            maxLength={255}
                            placeholder="Customer asked to cancel"
                            value={form.data.reason}
                            onChange={(event) => form.setData('reason', event.target.value)}
                            required
                        />
                    </Field>
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" variant="destructive" disabled={form.processing}>
                            Send refund
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}
