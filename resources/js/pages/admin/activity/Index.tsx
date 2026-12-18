import { formatAction, formatDate, type ActivityLog } from '@/components/activity-list';
import { DataTable, SearchFilter, SelectFilter, visitListing, type TableState } from '@/components/data-table';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import WorkspaceLayout from '@/layouts/workspace-layout';
import type { Paginated } from '@/types';

type Log = ActivityLog & { user_agent: string | null };

interface Filters {
    search: string | null;
    action: string | null;
    [key: string]: string | null;
}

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
    'account_delete_schedule',
    'account_delete_cancel',
    'account_delete',
    'account_anonymize',
    'account_restore',
    'account_purge',
    'impersonation_start',
    'impersonation_stop',
    'two_factor_enable',
    'two_factor_disable',
    'two_factor_recovery_used',
    'two_factor_recovery_regenerate',
    'export',
];

const url = '/app-splash/activity';

export default function Index({ logs, filters, table }: { logs: Paginated<Log>; filters: Filters; table: TableState }) {
    const set = (key: keyof Filters, value: string | null) => visitListing(url, { ...filters, [key]: value }, table);

    return (
        <WorkspaceLayout title="Activity log">
            <PageHeader title="Activity log" description="Who did what, and from where." />

            <DataTable
                table={table}
                page={logs}
                url={url}
                filters={filters}
                subject="entries"
                dateLabel="When"
                empty="No activity matches."
                toolbar={
                    <>
                        <SearchFilter
                            value={filters.search}
                            placeholder="Search descriptions"
                            onSearch={(value) => set('search', value)}
                        />
                        <SelectFilter
                            label="Action"
                            value={filters.action}
                            options={actions.map((action): [string, string] => [action, formatAction(action)])}
                            onChange={(value) => set('action', value)}
                        />
                    </>
                }
                activeFilters={[
                    ...(filters.search ? [{ key: 'search', label: 'Search', value: filters.search }] : []),
                    ...(filters.action
                        ? [{ key: 'action', label: 'Action', value: formatAction(filters.action) }]
                        : []),
                ]}
                cell={(log, key) => <LogCell log={log} column={key} />}
            />
        </WorkspaceLayout>
    );
}

function LogCell({ log, column }: { log: Log; column: string }) {
    switch (column) {
        case 'user':
            return log.user ? log.user.name : <span className="text-muted-foreground">System</span>;
        case 'action':
            return <Badge variant="secondary">{formatAction(log.action)}</Badge>;
        case 'description':
            return log.description;
        case 'origin':
            return (
                <span className="text-muted-foreground" title={log.user_agent ?? undefined}>
                    {log.ip_address ?? '—'}
                </span>
            );
        case 'created_at':
            return <span className="whitespace-nowrap text-muted-foreground">{formatDate(log.created_at)}</span>;
        default:
            return null;
    }
}
