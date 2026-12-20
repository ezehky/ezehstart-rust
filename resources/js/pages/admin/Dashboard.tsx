import { Link, usePage } from '@inertiajs/react';
import { ArrowRight, ArrowUpRight } from 'lucide-react';

import { formatAction, formatDate, type ActivityLog } from '@/components/activity-list';
import { ColumnChart, StatTile, type TrendPoint } from '@/components/dashboard/charts';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type SharedProps } from '@/types';

interface Metric {
    key: string;
    label: string;
    value: number;
    note: string;
    trend?: TrendPoint[];
    attention?: boolean;
}

interface Pending {
    key: string;
    label: string;
    message: string;
    href: string;
    since: string | null;
}

export default function Dashboard({
    metrics,
    signups,
    pending,
    recentActivity,
}: {
    metrics: Metric[];
    signups: TrendPoint[];
    pending: Pending[];
    recentActivity: ActivityLog[];
}) {
    const { auth } = usePage<SharedProps>().props;
    const firstName = auth.user?.name.split(' ')[0];

    return (
        <WorkspaceLayout title="Administration">
            <PageHeader title={`Welcome back, ${firstName}`} description="Here is the state of the site today." />

            <section className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3" aria-label="Site metrics">
                {metrics.map((metric) => (
                    <StatTile
                        key={metric.key}
                        label={metric.label}
                        value={metric.value}
                        note={metric.note}
                        trend={metric.trend}
                        attention={metric.attention}
                    />
                ))}
            </section>

            <Card>
                <CardHeader>
                    <CardTitle>Waiting on you</CardTitle>
                    <CardDescription>Records that stay here until somebody deals with them.</CardDescription>
                </CardHeader>
                <CardContent className="divide-y">
                    {pending.length === 0 && (
                        <p className="py-6 text-center text-sm text-muted-foreground">
                            Nothing is waiting. Everything has been dealt with.
                        </p>
                    )}
                    {pending.map((item) => (
                        <div
                            key={item.key}
                            className="flex items-start justify-between gap-4 py-4 first:pt-0 last:pb-0"
                        >
                            <div className="grid gap-0.5">
                                <p className="font-medium">{item.label}</p>
                                <p className="text-sm text-muted-foreground">{item.message}</p>
                                {item.since && (
                                    <p className="text-xs text-muted-foreground">
                                        Oldest from {formatDate(item.since)}
                                    </p>
                                )}
                            </div>
                            <Button asChild variant="ghost" size="sm">
                                <Link href={item.href}>
                                    Open <ArrowRight />
                                </Link>
                            </Button>
                        </div>
                    ))}
                </CardContent>
            </Card>

            <div className="grid gap-6 xl:grid-cols-[minmax(0,1.5fr)_minmax(340px,1fr)]">
                <ColumnChart
                    title="Sign-ups"
                    description="New accounts over the last six months."
                    points={signups}
                    valueLabel="Sign-ups"
                    empty="Sign-ups will appear as accounts are created."
                />

                <Card>
                    <CardHeader className="flex flex-row items-start justify-between gap-4">
                        <div className="grid gap-1.5">
                            <CardTitle>Recent activity</CardTitle>
                            <CardDescription>The latest audit events across the workspace.</CardDescription>
                        </div>
                        {covers(auth.gates['users.activity'], 'view') && (
                            <Button asChild variant="ghost" size="icon" aria-label="Open the activity log">
                                <Link href="/app-splash/activity">
                                    <ArrowUpRight />
                                </Link>
                            </Button>
                        )}
                    </CardHeader>
                    <CardContent className="divide-y">
                        {recentActivity.length === 0 && (
                            <p className="py-6 text-center text-sm text-muted-foreground">
                                No activity has been recorded yet.
                            </p>
                        )}
                        {recentActivity.map((log) => (
                            <div key={log.id} className="grid gap-1 py-3 text-sm first:pt-0 last:pb-0">
                                <p>
                                    <span className="font-medium">{log.user?.name ?? 'Someone'}</span>{' '}
                                    <span className="text-muted-foreground">{log.description}</span>
                                </p>
                                <div className="flex items-center gap-2 text-xs text-muted-foreground">
                                    <Badge variant="secondary">{formatAction(log.action)}</Badge>
                                    {formatDate(log.created_at)}
                                </div>
                            </div>
                        ))}
                    </CardContent>
                </Card>
            </div>
        </WorkspaceLayout>
    );
}
