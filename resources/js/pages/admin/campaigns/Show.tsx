import { Link, router, usePage } from '@inertiajs/react';
import { ArrowLeft, Copy } from 'lucide-react';

import { formatDate } from '@/components/activity-list';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type SharedProps } from '@/types';

import { statusVariant, type CampaignStatus } from './Index';

const url = '/app-splash/campaigns';

export default function CampaignShow({
    campaign,
    stats,
    failures,
    next,
    html,
}: {
    campaign: {
        id: number;
        name: string;
        subject: string;
        from: string;
        audience: string;
        status: CampaignStatus;
        status_label: string;
        recurrence: string;
        scheduled_at: string | null;
        sent_at: string | null;
        is_editable: boolean;
    };
    stats: { total: number; pending: number; queued: number; failed: number };
    failures: { email: string; error: string | null }[];
    next: { id: number; scheduled_at: string | null } | null;
    html: string;
}) {
    const access = usePage<SharedProps>().props.auth.gates['marketing.campaigns'];
    const facts: [string, string][] = [
        ['Subject', campaign.subject],
        ['From', campaign.from],
        ['Audience', campaign.audience],
        ['Repeats', campaign.recurrence],
        ['Started', campaign.scheduled_at ? formatDate(campaign.scheduled_at) : '—'],
        ['Finished', campaign.sent_at ? formatDate(campaign.sent_at) : '—'],
    ];
    const counts: [string, number][] = [
        ['Recipients', stats.total],
        ['Handed to the mailer', stats.queued],
        ['Waiting', stats.pending],
        ['Failed', stats.failed],
    ];

    return (
        <WorkspaceLayout title={campaign.name}>
            <PageHeader
                title={campaign.name}
                description="What went out, and to how many. A sent campaign can't change; duplicate it to send again."
                actions={
                    <>
                        <Button variant="outline" asChild>
                            <Link href={`${url}?view=sent`}>
                                <ArrowLeft /> Campaigns
                            </Link>
                        </Button>
                        {covers(access, 'create') && (
                            <Button variant="outline" onClick={() => router.post(`${url}/${campaign.id}/copies`)}>
                                <Copy /> Duplicate
                            </Button>
                        )}
                    </>
                }
            />

            <div className="grid gap-4 sm:grid-cols-4">
                {counts.map(([label, value]) => (
                    <Card key={label}>
                        <CardContent>
                            <p className="text-sm text-muted-foreground">{label}</p>
                            <p className="text-2xl font-semibold">{value.toLocaleString()}</p>
                        </CardContent>
                    </Card>
                ))}
            </div>

            <div className="grid gap-6 lg:grid-cols-[20rem_1fr]">
                <div className="grid content-start gap-6">
                    <Card>
                        <CardHeader>
                            <CardTitle className="flex items-center gap-2">
                                Details <Badge variant={statusVariant(campaign.status)}>{campaign.status_label}</Badge>
                            </CardTitle>
                        </CardHeader>
                        <CardContent>
                            <dl className="grid gap-2 text-sm">
                                {facts.map(([label, value]) => (
                                    <div key={label}>
                                        <dt className="text-muted-foreground">{label}</dt>
                                        <dd>{value}</dd>
                                    </div>
                                ))}
                            </dl>
                            {next && (
                                <p className="mt-4 text-sm">
                                    Next run{' '}
                                    <Link href={`${url}/${next.id}/edit`} className="underline">
                                        {next.scheduled_at ? formatDate(next.scheduled_at) : 'scheduled'}
                                    </Link>
                                    .
                                </p>
                            )}
                        </CardContent>
                    </Card>
                    {failures.length > 0 && (
                        <Card>
                            <CardHeader>
                                <CardTitle>Failed addresses</CardTitle>
                            </CardHeader>
                            <CardContent className="grid gap-2 text-sm">
                                {failures.map((failure) => (
                                    <div key={failure.email}>
                                        <p className="font-medium">{failure.email}</p>
                                        <p className="text-xs break-words text-muted-foreground">{failure.error}</p>
                                    </div>
                                ))}
                            </CardContent>
                        </Card>
                    )}
                </div>
                <Card>
                    <CardHeader>
                        <CardTitle>The email</CardTitle>
                    </CardHeader>
                    <CardContent>
                        {html ? (
                            <iframe
                                title="The email"
                                sandbox=""
                                srcDoc={html}
                                className="h-[75svh] w-full rounded border bg-white"
                            />
                        ) : (
                            <p className="text-sm text-muted-foreground">
                                The account that wrote it is gone, so it can't be shown.
                            </p>
                        )}
                    </CardContent>
                </Card>
            </div>
        </WorkspaceLayout>
    );
}
