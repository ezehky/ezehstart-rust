import { router } from '@inertiajs/react';

import { formatAction, formatDate, type ActivityLog } from '@/components/activity-list';
import { PageHeader } from '@/components/page-header';
import { Pagination } from '@/components/pagination';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';
import type { Paginated } from '@/types';

const actions = [
    'login',
    'logout',
    'register',
    'email_verified',
    'password_reset',
    'password_update',
    'profile_update',
    'user_update',
    'role_create',
    'role_update',
    'role_delete',
    'settings_update',
];

export default function Index({ logs, filters }: { logs: Paginated<ActivityLog>; filters: { action: string | null } }) {
    return (
        <WorkspaceLayout title="Activity log">
            <PageHeader
                title="Activity log"
                description="Who did what, and from where."
                actions={
                    <select
                        aria-label="Filter by action"
                        className="h-9 rounded-md border border-input bg-transparent px-3 text-sm shadow-xs"
                        value={filters.action ?? ''}
                        onChange={(event) =>
                            router.get(
                                '/app-splash/activity',
                                event.target.value ? { action: event.target.value } : {},
                                {
                                    preserveState: true,
                                },
                            )
                        }
                    >
                        <option value="">Every action</option>
                        {actions.map((action) => (
                            <option key={action} value={action}>
                                {formatAction(action)}
                            </option>
                        ))}
                    </select>
                }
            />

            <Card className="py-0">
                <CardContent className="overflow-x-auto px-0">
                    <table className="w-full text-sm">
                        <thead className="border-b text-left text-muted-foreground">
                            <tr>
                                <th className="px-4 py-3 font-medium">When</th>
                                <th className="px-4 py-3 font-medium">Who</th>
                                <th className="px-4 py-3 font-medium">Action</th>
                                <th className="px-4 py-3 font-medium">Description</th>
                                <th className="px-4 py-3 font-medium">IP</th>
                            </tr>
                        </thead>
                        <tbody className="divide-y">
                            {logs.data.map((log) => (
                                <tr key={log.id}>
                                    <td className="px-4 py-3 whitespace-nowrap text-muted-foreground">
                                        {formatDate(log.created_at)}
                                    </td>
                                    <td className="px-4 py-3">{log.user?.name ?? '—'}</td>
                                    <td className="px-4 py-3">
                                        <Badge variant="secondary">{formatAction(log.action)}</Badge>
                                    </td>
                                    <td className="px-4 py-3">{log.description}</td>
                                    <td className="px-4 py-3 text-muted-foreground">{log.ip_address ?? '—'}</td>
                                </tr>
                            ))}
                            {logs.data.length === 0 && (
                                <tr>
                                    <td colSpan={5} className="px-4 py-8 text-center text-muted-foreground">
                                        No activity recorded.
                                    </td>
                                </tr>
                            )}
                        </tbody>
                    </table>
                </CardContent>
            </Card>

            <Pagination page={logs} />
        </WorkspaceLayout>
    );
}
