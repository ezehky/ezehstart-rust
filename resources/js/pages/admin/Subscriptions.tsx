import { router, usePage } from '@inertiajs/react';
import { AlertTriangle, Hourglass, Repeat, RotateCw } from 'lucide-react';

import { formatDate } from '@/components/activity-list';
import { ConfirmDialog } from '@/components/confirm-dialog';
import { DataTable, SelectFilter, visitListing, type TableState } from '@/components/data-table';
import { InputError } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { useMoney } from '@/lib/money';
import { covers, type Paginated, type SharedProps } from '@/types';

type Status = 'pending' | 'active' | 'past_due' | 'cancelled' | 'expired' | 'trialing';

interface Row {
    id: number;
    user: { id: number; name: string; email: string } | null;
    plan: string;
    amount: number;
    currency: string;
    per_label: string | null;
    vendor: string | null;
    status: Status;
    status_label: string;
    current_period_ends_at: string | null;
    created_at: string;
    can_cancel: boolean;
    can_resume: boolean;
}

interface Filters {
    status: Status | null;
    [key: string]: string | null;
}

const url = '/app-splash/subscriptions';

export default function Subscriptions({
    subscriptions,
    filters,
    metrics,
    statuses,
    table,
}: {
    subscriptions: Paginated<Row>;
    filters: Filters;
    metrics: { active: number; trialing: number; past_due: number };
    statuses: { value: Status; label: string }[];
    table: TableState;
}) {
    const { gates } = usePage<SharedProps>().props.auth;
    const { errors } = usePage<{ errors: Record<string, string> }>().props;
    const access = gates['finance.subscriptions'];
    const money = useMoney();
    const set = (key: keyof Filters, value: string | null) => visitListing(url, { ...filters, [key]: value }, table);

    return (
        <WorkspaceLayout title="Subscriptions">
            <PageHeader
                title="Subscriptions"
                description="Everybody on a plan, kept in step with what each vendor bills. Refresh asks the vendor when a webhook seems to have gone missing."
            />

            <div className="grid gap-4 sm:grid-cols-3">
                <Metric icon={Repeat} label="Paying" value={metrics.active} onClick={() => set('status', 'active')} />
                <Metric
                    icon={Hourglass}
                    label="On a trial"
                    value={metrics.trialing}
                    onClick={() => set('status', 'trialing')}
                />
                <Metric
                    icon={AlertTriangle}
                    label="Past due"
                    value={metrics.past_due}
                    onClick={() => set('status', 'past_due')}
                />
            </div>

            <InputError message={errors.subscription} />

            <DataTable
                table={table}
                page={subscriptions}
                url={url}
                filters={filters}
                subject="subscriptions"
                dateLabel="Started"
                empty="No subscriptions match."
                toolbar={
                    <SelectFilter
                        label="Status"
                        value={filters.status}
                        options={statuses.map((status) => [status.value, status.label])}
                        onChange={(value) => set('status', value)}
                    />
                }
                activeFilters={
                    filters.status
                        ? [
                              {
                                  key: 'status',
                                  label: 'Status',
                                  value:
                                      statuses.find((status) => status.value === filters.status)?.label ??
                                      filters.status,
                              },
                          ]
                        : []
                }
                cell={(row, column) => {
                    switch (column) {
                        case 'user':
                            return row.user ? (
                                <div>
                                    <p className="font-medium">{row.user.name}</p>
                                    <p className="text-xs text-muted-foreground">{row.user.email}</p>
                                </div>
                            ) : (
                                '—'
                            );
                        case 'plan':
                            return row.plan;
                        case 'amount':
                            return row.per_label ? `${money(row.amount)} / ${row.per_label}` : 'Free trial';
                        case 'vendor':
                            return row.vendor ?? 'Trial';
                        case 'status':
                            return (
                                <div className="flex flex-wrap items-center gap-2">
                                    <Badge
                                        variant={
                                            row.status === 'past_due'
                                                ? 'destructive'
                                                : row.status === 'active'
                                                  ? 'secondary'
                                                  : 'outline'
                                        }
                                    >
                                        {row.status_label}
                                    </Badge>
                                    {covers(access, 'modify') && row.vendor && (
                                        <Button
                                            size="sm"
                                            variant="outline"
                                            onClick={() =>
                                                router.post(`${url}/${row.id}/refresh`, {}, { preserveScroll: true })
                                            }
                                        >
                                            <RotateCw /> Refresh
                                        </Button>
                                    )}
                                    {covers(access, 'modify') && row.can_cancel && (
                                        <ConfirmDialog
                                            trigger={
                                                <Button size="sm" variant="outline">
                                                    Cancel
                                                </Button>
                                            }
                                            title={`Cancel ${row.user?.name ?? 'this member'}'s subscription?`}
                                            consequence="It won't renew. They keep access until the end of the period already paid for."
                                            confirmLabel="Cancel subscription"
                                            href={`${url}/${row.id}/cancellation`}
                                            method="post"
                                        />
                                    )}
                                    {covers(access, 'modify') && row.can_resume && (
                                        <Button
                                            size="sm"
                                            variant="outline"
                                            onClick={() =>
                                                router.delete(`${url}/${row.id}/cancellation`, { preserveScroll: true })
                                            }
                                        >
                                            Resume
                                        </Button>
                                    )}
                                </div>
                            );
                        case 'current_period_ends_at':
                            return (
                                <span className="text-muted-foreground">
                                    {row.current_period_ends_at ? formatDate(row.current_period_ends_at) : '—'}
                                </span>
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

function Metric({
    icon: Icon,
    label,
    value,
    onClick,
}: {
    icon: typeof Repeat;
    label: string;
    value: number;
    onClick: () => void;
}) {
    return (
        <Card className="transition-colors hover:bg-muted/50">
            <button type="button" className="w-full" onClick={onClick}>
                <CardContent className="flex items-center gap-3">
                    <Icon className="size-5 text-muted-foreground" />
                    <div className="text-left">
                        <p className="text-sm text-muted-foreground">{label}</p>
                        <p className="text-2xl font-semibold">{value.toLocaleString()}</p>
                    </div>
                </CardContent>
            </button>
        </Card>
    );
}
