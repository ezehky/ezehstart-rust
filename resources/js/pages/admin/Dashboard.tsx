import { PageHeader } from '@/components/page-header';
import { formatAction, formatDate, type ActivityLog } from '@/components/activity-list';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';

interface Stats {
    members: number;
    admins: number;
    unverified: number;
    joinedThisWeek: number;
}

export default function Dashboard({ stats, recentActivity }: { stats: Stats; recentActivity: ActivityLog[] }) {
    const tiles = [
        { label: 'Members', value: stats.members },
        { label: 'Joined this week', value: stats.joinedThisWeek },
        { label: 'Waiting on verification', value: stats.unverified },
        { label: 'Administrators', value: stats.admins },
    ];

    return (
        <WorkspaceLayout title="Administration">
            <PageHeader title="Administration" description="What's happening across the site." />

            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                {tiles.map((tile) => (
                    <Card key={tile.label} className="gap-2 py-5">
                        <CardHeader>
                            <CardDescription>{tile.label}</CardDescription>
                            <CardTitle className="text-3xl tabular-nums">{tile.value.toLocaleString()}</CardTitle>
                        </CardHeader>
                    </Card>
                ))}
            </div>

            <Card>
                <CardHeader>
                    <CardTitle>Recent activity</CardTitle>
                </CardHeader>
                <CardContent className="divide-y">
                    {recentActivity.length === 0 && <p className="text-sm text-muted-foreground">Nothing yet.</p>}
                    {recentActivity.map((log) => (
                        <div key={log.id} className="flex flex-wrap items-center gap-3 py-3 text-sm">
                            <Badge variant="secondary">{formatAction(log.action)}</Badge>
                            <span className="font-medium">{log.user?.name ?? 'Someone'}</span>
                            <span className="text-muted-foreground">{log.description}</span>
                            <span className="ml-auto text-xs text-muted-foreground">{formatDate(log.created_at)}</span>
                        </div>
                    ))}
                </CardContent>
            </Card>
        </WorkspaceLayout>
    );
}
