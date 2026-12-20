import { Link, usePage } from '@inertiajs/react';
import { ArrowRight } from 'lucide-react';

import { formatDate, type ActivityLog } from '@/components/activity-list';
import { StatTile } from '@/components/dashboard/charts';
import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';
import type { SharedProps } from '@/types';

interface NextStep {
    key: string;
    label: string;
    description: string;
    href: string;
    cta: string;
}

interface Overview {
    completion: number;
    verified: boolean;
    email: string;
    memberSince: string;
    timezone: string;
}

export default function Dashboard({
    overview,
    nextSteps,
    recentActivity,
}: {
    overview: Overview;
    nextSteps: NextStep[];
    recentActivity: ActivityLog[];
}) {
    const { auth } = usePage<SharedProps>().props;
    const memberSince = new Date(overview.memberSince).toLocaleDateString(undefined, { dateStyle: 'medium' });

    return (
        <WorkspaceLayout title="Dashboard">
            <PageHeader
                title={`Welcome, ${auth.user?.name.split(' ')[0]}`}
                description="Here's where your account stands."
            />

            <section className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4" aria-label="Account overview">
                <StatTile
                    label="Profile completion"
                    value={`${overview.completion}%`}
                    note="Fill in the gaps on your profile"
                    attention={overview.completion < 100}
                />
                <StatTile
                    label="Email"
                    value={overview.verified ? 'Verified' : 'Unverified'}
                    note={overview.email}
                    attention={!overview.verified}
                />
                <StatTile label="Member since" value={memberSince} note="The day you signed up" />
                <StatTile label="Timezone" value={overview.timezone} note="Times on this site are shown in it" />
            </section>

            <div className="grid gap-6 xl:grid-cols-[minmax(0,1.1fr)_minmax(340px,0.9fr)]">
                <Card>
                    <CardHeader>
                        <CardTitle>Next steps</CardTitle>
                        <CardDescription>Things worth doing before you go any further.</CardDescription>
                    </CardHeader>
                    <CardContent className="divide-y">
                        {nextSteps.length === 0 && (
                            <p className="py-6 text-center text-sm text-muted-foreground">
                                Your account is fully set up. Nothing to do here.
                            </p>
                        )}
                        {nextSteps.map((step) => (
                            <div
                                key={step.key}
                                className="flex items-start justify-between gap-4 py-4 first:pt-0 last:pb-0"
                            >
                                <div className="grid gap-0.5">
                                    <p className="font-medium">{step.label}</p>
                                    <p className="text-sm text-muted-foreground">{step.description}</p>
                                </div>
                                <Button asChild variant="ghost" size="sm">
                                    <Link href={step.href}>
                                        {step.cta} <ArrowRight />
                                    </Link>
                                </Button>
                            </div>
                        ))}
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Your activity</CardTitle>
                        <CardDescription>A record of what has happened on your account.</CardDescription>
                    </CardHeader>
                    <CardContent className="divide-y">
                        {recentActivity.length === 0 && (
                            <p className="py-6 text-center text-sm text-muted-foreground">
                                Nothing has been recorded yet.
                            </p>
                        )}
                        {recentActivity.map((log) => (
                            <div key={log.id} className="grid gap-1 py-3 text-sm first:pt-0 last:pb-0">
                                <p>{log.description}</p>
                                <p className="text-xs text-muted-foreground">{formatDate(log.created_at)}</p>
                            </div>
                        ))}
                    </CardContent>
                </Card>
            </div>
        </WorkspaceLayout>
    );
}
