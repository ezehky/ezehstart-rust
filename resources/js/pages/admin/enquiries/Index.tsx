import { Link, usePage } from '@inertiajs/react';
import { CalendarDays, CheckCircle2, Inbox, Loader } from 'lucide-react';

import { formatDate } from '@/components/activity-list';
import { DataTable, SearchFilter, visitListing, type TableState } from '@/components/data-table';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type Paginated, type SharedProps } from '@/types';

export type EnquiryStatus = 'new' | 'in_review' | 'closed';

interface Row {
    id: number;
    name: string | null;
    email: string | null;
    type: string;
    role: string | null;
    has_cv: boolean;
    status: EnquiryStatus;
    created_at: string;
}

interface Filters {
    search: string | null;
    status: EnquiryStatus | null;
    type: string | null;
    [key: string]: string | null;
}

const url = '/app-splash/enquiries';

export const statusLabels: Record<EnquiryStatus, string> = {
    new: 'New',
    in_review: 'In review',
    closed: 'Closed',
};

export function StatusBadge({ status }: { status: EnquiryStatus }) {
    const variant = status === 'new' ? 'default' : status === 'in_review' ? 'secondary' : 'outline';

    return <Badge variant={variant}>{statusLabels[status]}</Badge>;
}

const selectClass = 'h-9 rounded-md border border-input bg-transparent px-3 text-sm shadow-xs';

export default function Enquiries({
    enquiries,
    filters,
    metrics,
    types,
    table,
}: {
    enquiries: Paginated<Row>;
    filters: Filters;
    metrics: { new: number; in_review: number; closed: number; recent: number };
    types: { value: string; label: string }[];
    table: TableState;
}) {
    const { gates } = usePage<SharedProps>().props.auth;
    const canDelete = covers(gates['website.enquiries'], 'full');
    const set = (key: keyof Filters, value: string | null) =>
        visitListing(url, { ...filters, [key]: value || null }, table);

    return (
        <WorkspaceLayout title="Enquiries">
            <PageHeader
                title="Enquiries"
                description="Everything sent through the contact form, kept whether or not its email arrived."
            />

            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                <Metric icon={Inbox} label="New" value={metrics.new} />
                <Metric icon={Loader} label="In review" value={metrics.in_review} />
                <Metric icon={CheckCircle2} label="Closed" value={metrics.closed} />
                <Metric icon={CalendarDays} label="Received in 30 days" value={metrics.recent} />
            </div>

            <DataTable
                table={table}
                page={enquiries}
                url={url}
                filters={filters}
                subject="enquiries"
                dateLabel="Received"
                empty="No enquiries match."
                bulkDelete={
                    canDelete
                        ? {
                              consequence:
                                  'The messages go for good. A sender whose last enquiry this was goes too, with any CV on file.',
                          }
                        : undefined
                }
                toolbar={
                    <>
                        <SearchFilter
                            value={filters.search}
                            placeholder="Search names, addresses, messages"
                            onSearch={(value) => set('search', value)}
                        />
                        <select
                            aria-label="Status"
                            className={selectClass}
                            value={filters.status ?? ''}
                            onChange={(event) => set('status', event.target.value)}
                        >
                            <option value="">Any status</option>
                            {Object.entries(statusLabels).map(([value, label]) => (
                                <option key={value} value={value}>
                                    {label}
                                </option>
                            ))}
                        </select>
                        <select
                            aria-label="About"
                            className={selectClass}
                            value={filters.type ?? ''}
                            onChange={(event) => set('type', event.target.value)}
                        >
                            <option value="">Anything</option>
                            {types.map((type) => (
                                <option key={type.value} value={type.value}>
                                    {type.label}
                                </option>
                            ))}
                        </select>
                    </>
                }
                activeFilters={filters.search ? [{ key: 'search', label: 'Search', value: filters.search }] : []}
                cell={(row, column) => {
                    switch (column) {
                        case 'name':
                            return (
                                <Link href={`${url}/${row.id}`} className="grid hover:underline">
                                    <span className="font-medium">{row.name}</span>
                                    <span className="text-xs text-muted-foreground">{row.email}</span>
                                </Link>
                            );
                        case 'type':
                            return (
                                <span className="flex items-center gap-2">
                                    {row.type}
                                    {row.has_cv && <Badge variant="outline">CV</Badge>}
                                </span>
                            );
                        case 'role':
                            return row.role ?? <span className="text-muted-foreground">-</span>;
                        case 'status':
                            return <StatusBadge status={row.status} />;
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

function Metric({ icon: Icon, label, value }: { icon: typeof Inbox; label: string; value: number }) {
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
