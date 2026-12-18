import { Link } from '@inertiajs/react';

import { formatDate } from '@/components/activity-list';
import { DataTable, SearchFilter, SelectFilter, visitListing, type TableState } from '@/components/data-table';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { userStatusLabels, type Paginated, type User, type UserStatus } from '@/types';

interface Filters {
    search: string | null;
    status: UserStatus | null;
    [key: string]: string | null;
}

const url = '/app-splash/members';

export default function Index({
    members,
    filters,
    table,
}: {
    members: Paginated<User>;
    filters: Filters;
    table: TableState;
}) {
    const set = (key: keyof Filters, value: string | null) => visitListing(url, { ...filters, [key]: value }, table);

    return (
        <WorkspaceLayout title="Members">
            <PageHeader title="Members" description={`${members.total.toLocaleString()} accounts`} />

            <DataTable
                table={table}
                page={members}
                url={url}
                filters={filters}
                subject="members"
                dateLabel="Joined"
                empty="No members match."
                toolbar={
                    <>
                        <SearchFilter
                            value={filters.search}
                            placeholder="Search name or email"
                            onSearch={(value) => set('search', value)}
                        />
                        <SelectFilter
                            label="Status"
                            value={filters.status}
                            options={Object.entries(userStatusLabels)}
                            onChange={(value) => set('status', value)}
                        />
                    </>
                }
                activeFilters={[
                    ...(filters.search ? [{ key: 'search', label: 'Search', value: filters.search }] : []),
                    ...(filters.status
                        ? [{ key: 'status', label: 'Status', value: userStatusLabels[filters.status] }]
                        : []),
                ]}
                cell={(member, key) => <MemberCell member={member} column={key} />}
            />
        </WorkspaceLayout>
    );
}

function MemberCell({ member, column }: { member: User; column: string }) {
    switch (column) {
        case 'name':
            return (
                <Link href={`${url}/${member.id}`} className="font-medium hover:underline">
                    {member.name}
                </Link>
            );
        case 'email':
            return (
                <>
                    {member.email}
                    {!member.email_verified_at && (
                        <Badge variant="outline" className="ml-2">
                            Unverified
                        </Badge>
                    )}
                </>
            );
        case 'phone_number':
            return member.phone_number ?? '—';
        case 'status':
            return (
                <Badge variant={member.status === 'active' ? 'secondary' : 'destructive'}>
                    {userStatusLabels[member.status]}
                </Badge>
            );
        case 'last_seen_at':
            return (
                <span className="text-muted-foreground">
                    {member.last_seen_at ? formatDate(member.last_seen_at) : 'Never'}
                </span>
            );
        case 'created_at':
            return <span className="text-muted-foreground">{formatDate(member.created_at)}</span>;
        default:
            return null;
    }
}
