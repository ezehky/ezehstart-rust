import { router, usePage } from '@inertiajs/react';
import { AtSign, CalendarDays, Mail, Users } from 'lucide-react';

import { formatDate } from '@/components/activity-list';
import { ConfirmDialog } from '@/components/confirm-dialog';
import { DataTable, SearchFilter, visitListing, type TableState } from '@/components/data-table';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type Paginated, type SharedProps } from '@/types';

type Membership = 'subscribed' | 'unsubscribed' | 'list_only' | 'everybody';

interface Row {
    id: number;
    email: string;
    user_id: number | null;
    kind: string;
    subscribed: boolean;
    unsubscribed_at: string | null;
    created_at: string;
}

interface Filters {
    search: string | null;
    membership: Membership | null;
    [key: string]: string | null;
}

const url = '/app-splash/newsletter';

const memberships: [Membership, string][] = [
    ['subscribed', 'Subscribed'],
    ['unsubscribed', 'Unsubscribed'],
    ['list_only', 'List only (no account)'],
    ['everybody', 'Everybody'],
];

export default function Newsletter({
    subscribers,
    filters,
    metrics,
    table,
}: {
    subscribers: Paginated<Row>;
    filters: Filters;
    metrics: { subscribed: number; members: number; list_only: number; recent: number };
    table: TableState;
}) {
    const { gates } = usePage<SharedProps>().props.auth;
    const canModify = covers(gates['users.newsletter'], 'modify');
    const membership = filters.membership ?? 'subscribed';
    const set = (key: keyof Filters, value: string | null) => visitListing(url, { ...filters, [key]: value }, table);

    return (
        <WorkspaceLayout title="Newsletter">
            <PageHeader
                title="Newsletter"
                description="Everybody who signed up from the footer or the popup. Unsubscribing keeps the address, so it never gets mail again by accident."
            />

            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                <Metric icon={Mail} label="On the list" value={metrics.subscribed} />
                <Metric icon={Users} label="With an account" value={metrics.members} />
                <Metric icon={AtSign} label="Address only" value={metrics.list_only} />
                <Metric icon={CalendarDays} label="Joined in 30 days" value={metrics.recent} />
            </div>

            <DataTable
                table={table}
                page={subscribers}
                url={url}
                filters={filters}
                subject="newsletter subscribers"
                dateLabel="Added"
                empty="No addresses match."
                toolbar={
                    <>
                        <SearchFilter
                            value={filters.search}
                            placeholder="Search addresses"
                            onSearch={(value) => set('search', value)}
                        />
                        <select
                            aria-label="Showing"
                            className="h-9 rounded-md border border-input bg-transparent px-3 text-sm shadow-xs"
                            value={membership}
                            onChange={(event) => set('membership', event.target.value)}
                        >
                            {memberships.map(([value, label]) => (
                                <option key={value} value={value}>
                                    {label}
                                </option>
                            ))}
                        </select>
                    </>
                }
                activeFilters={filters.search ? [{ key: 'search', label: 'Search', value: filters.search }] : []}
                cell={(row, column) => {
                    switch (column) {
                        case 'email':
                            return <span className="font-medium">{row.email}</span>;
                        case 'kind':
                            return <Badge variant={row.user_id ? 'secondary' : 'outline'}>{row.kind}</Badge>;
                        case 'subscribed':
                            return (
                                <div className="flex flex-wrap items-center gap-2">
                                    <span className={row.subscribed ? undefined : 'text-muted-foreground'}>
                                        {row.subscribed
                                            ? 'Subscribed'
                                            : `Left ${row.unsubscribed_at ? formatDate(row.unsubscribed_at) : ''}`}
                                    </span>
                                    {canModify &&
                                        (row.subscribed ? (
                                            <ConfirmDialog
                                                trigger={
                                                    <Button size="sm" variant="outline">
                                                        Unsubscribe
                                                    </Button>
                                                }
                                                title={`Take ${row.email} off the newsletter?`}
                                                consequence="They stop getting newsletters and campaigns. They can sign up again themselves."
                                                confirmLabel="Unsubscribe"
                                                href={`${url}/${row.id}/membership`}
                                            />
                                        ) : (
                                            <Button
                                                size="sm"
                                                variant="outline"
                                                onClick={() =>
                                                    router.post(
                                                        `${url}/${row.id}/membership`,
                                                        {},
                                                        { preserveScroll: true },
                                                    )
                                                }
                                            >
                                                Resubscribe
                                            </Button>
                                        ))}
                                </div>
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

function Metric({ icon: Icon, label, value }: { icon: typeof Mail; label: string; value: number }) {
    return (
        <Card>
            <CardContent className="flex items-center gap-3">
                <Icon className="size-5 text-muted-foreground" />
                <div>
                    <p className="text-sm text-muted-foreground">{label}</p>
                    <p className="text-2xl font-semibold">{value.toLocaleString()}</p>
                </div>
            </CardContent>
        </Card>
    );
}
