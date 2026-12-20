import { Link, router, usePage } from '@inertiajs/react';
import { CalendarClock, Copy, FilePen, MailCheck, Pencil, Plus, Send, Trash2, Undo2 } from 'lucide-react';
import { useState } from 'react';

import { formatDate } from '@/components/activity-list';
import { ConfirmDialog } from '@/components/confirm-dialog';
import { DataTable, SearchFilter, visitListing, type TableState } from '@/components/data-table';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type Paginated, type SharedProps } from '@/types';

export type CampaignStatus = 'draft' | 'scheduled' | 'sending' | 'sent' | 'failed';

interface Row {
    id: number;
    name: string;
    subject: string;
    audience: string;
    status: CampaignStatus;
    status_label: string;
    recurrence: string;
    recurrence_label: string;
    scheduled_at: string | null;
    sent_at: string | null;
    estimated_recipients: number | null;
    is_editable: boolean;
}

interface Filters {
    search: string | null;
    view: 'outbox' | 'sent' | null;
    [key: string]: string | null;
}

const url = '/app-splash/campaigns';

export const statusVariant = (status: CampaignStatus) =>
    status === 'sent' ? 'secondary' : status === 'failed' ? 'destructive' : 'outline';

export default function CampaignIndex({
    campaigns,
    filters,
    metrics,
    templates,
    table,
}: {
    campaigns: Paginated<Row>;
    filters: Filters;
    metrics: { drafts: number; scheduled: number; sent: number; delivered: number };
    templates: { id: number; name: string; description: string | null }[];
    table: TableState;
}) {
    const access = usePage<SharedProps>().props.auth.gates['marketing.campaigns'];
    const view = filters.view ?? 'outbox';
    const set = (key: keyof Filters, value: string | null) => visitListing(url, { ...filters, [key]: value }, table);
    const [starting, setStarting] = useState(false);

    return (
        <WorkspaceLayout title="Campaigns">
            <PageHeader
                title="Campaigns"
                description="Email to the newsletter, to members or to a list of addresses. Anybody who unsubscribed is always left out."
                actions={
                    covers(access, 'create') && (
                        <Button onClick={() => (templates.length ? setStarting(true) : router.visit(`${url}/create`))}>
                            <Plus /> New campaign
                        </Button>
                    )
                }
            />

            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                <Metric icon={FilePen} label="Drafts" value={metrics.drafts} />
                <Metric icon={CalendarClock} label="Scheduled" value={metrics.scheduled} />
                <Metric icon={Send} label="Sent" value={metrics.sent} />
                <Metric icon={MailCheck} label="Emails handed over" value={metrics.delivered} />
            </div>

            <DataTable
                table={table}
                page={campaigns}
                url={url}
                filters={filters}
                subject="campaigns"
                empty={view === 'sent' ? 'Nothing has gone out yet.' : 'No drafts or scheduled campaigns.'}
                bulkDelete={
                    covers(access, 'full')
                        ? {
                              consequence:
                                  'The campaigns and their send records go for good. One that is sending right now is left alone.',
                          }
                        : undefined
                }
                toolbar={
                    <>
                        <div className="flex gap-1">
                            {(['outbox', 'sent'] as const).map((option) => (
                                <Button
                                    key={option}
                                    size="sm"
                                    variant={view === option ? 'default' : 'outline'}
                                    onClick={() => set('view', option)}
                                >
                                    {option === 'outbox' ? 'Drafts and scheduled' : 'Sent'}
                                </Button>
                            ))}
                        </div>
                        <SearchFilter
                            value={filters.search}
                            placeholder="Search campaigns"
                            onSearch={(value) => set('search', value)}
                        />
                    </>
                }
                activeFilters={filters.search ? [{ key: 'search', label: 'Search', value: filters.search }] : []}
                cell={(row, column) => {
                    switch (column) {
                        case 'name':
                            return (
                                <Link
                                    href={
                                        row.is_editable && covers(access, 'modify')
                                            ? `${url}/${row.id}/edit`
                                            : `${url}/${row.id}`
                                    }
                                    className="grid"
                                >
                                    <span className="font-medium hover:underline">{row.name}</span>
                                    <span className="text-xs text-muted-foreground">
                                        {row.subject || 'No subject yet'}
                                    </span>
                                </Link>
                            );
                        case 'audience':
                            return (
                                <span className="text-muted-foreground">
                                    {row.audience}
                                    {row.estimated_recipients !== null &&
                                        ` · ${row.estimated_recipients.toLocaleString()}`}
                                </span>
                            );
                        case 'status':
                            return (
                                <div className="flex flex-wrap items-center gap-2">
                                    <Badge variant={statusVariant(row.status)}>{row.status_label}</Badge>
                                    {row.recurrence !== 'none' && (
                                        <Badge variant="outline">{row.recurrence_label}</Badge>
                                    )}
                                </div>
                            );
                        case 'scheduled_at':
                            return row.scheduled_at ? formatDate(row.scheduled_at) : '—';
                        case 'sent_at':
                            return (
                                <div className="flex flex-wrap items-center gap-2">
                                    <span className="text-muted-foreground">
                                        {row.sent_at ? formatDate(row.sent_at) : '—'}
                                    </span>
                                    {row.is_editable && covers(access, 'modify') && (
                                        <Button size="sm" variant="outline" asChild>
                                            <Link href={`${url}/${row.id}/edit`}>
                                                <Pencil /> Edit
                                            </Link>
                                        </Button>
                                    )}
                                    {row.status === 'scheduled' && covers(access, 'modify') && (
                                        <ConfirmDialog
                                            trigger={
                                                <Button size="sm" variant="outline">
                                                    <Undo2 /> Unschedule
                                                </Button>
                                            }
                                            title={`Take ${row.name} off the schedule?`}
                                            consequence="It goes back to being a draft. Nothing is sent."
                                            confirmLabel="Unschedule"
                                            href={`${url}/${row.id}/schedule`}
                                        />
                                    )}
                                    {covers(access, 'create') && (
                                        <Button
                                            size="sm"
                                            variant="outline"
                                            onClick={() => router.post(`${url}/${row.id}/copies`)}
                                        >
                                            <Copy /> Duplicate
                                        </Button>
                                    )}
                                    {row.status !== 'sending' && covers(access, 'full') && (
                                        <ConfirmDialog
                                            trigger={
                                                <Button size="sm" variant="outline">
                                                    <Trash2 /> Delete
                                                </Button>
                                            }
                                            title={`Delete ${row.name}?`}
                                            consequence={
                                                row.is_editable
                                                    ? 'The draft is gone for good, and it will not be sent.'
                                                    : 'Its record of who it went to is deleted with it.'
                                            }
                                            href={`${url}/${row.id}`}
                                        />
                                    )}
                                </div>
                            );
                        default:
                            return null;
                    }
                }}
            />

            <Dialog open={starting} onOpenChange={setStarting}>
                <DialogContent className="sm:max-w-lg">
                    <DialogHeader>
                        <DialogTitle>Start a campaign</DialogTitle>
                        <DialogDescription>From a template, or from an empty email.</DialogDescription>
                    </DialogHeader>
                    <div className="grid gap-2">
                        <Link href={`${url}/create`} className="rounded-md border p-3 hover:bg-muted">
                            <p className="font-medium">Blank</p>
                            <p className="text-sm text-muted-foreground">Start with nothing but the default footer.</p>
                        </Link>
                        {templates.map((template) => (
                            <Link
                                key={template.id}
                                href={`${url}/create?template=${template.id}`}
                                className="rounded-md border p-3 hover:bg-muted"
                            >
                                <p className="font-medium">{template.name}</p>
                                {template.description && (
                                    <p className="text-sm text-muted-foreground">{template.description}</p>
                                )}
                            </Link>
                        ))}
                    </div>
                </DialogContent>
            </Dialog>
        </WorkspaceLayout>
    );
}

function Metric({ icon: Icon, label, value }: { icon: typeof Send; label: string; value: number }) {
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
