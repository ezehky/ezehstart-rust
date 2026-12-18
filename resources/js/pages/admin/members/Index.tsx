import { Link, router } from '@inertiajs/react';
import { useState } from 'react';

import { formatDate } from '@/components/activity-list';
import { PageHeader } from '@/components/page-header';
import { Pagination } from '@/components/pagination';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import WorkspaceLayout from '@/layouts/workspace-layout';
import type { Paginated, User } from '@/types';

export default function Index({ members, filters }: { members: Paginated<User>; filters: { search: string | null } }) {
    const [search, setSearch] = useState(filters.search ?? '');

    function submit(event: React.FormEvent) {
        event.preventDefault();
        router.get('/app-splash/members', search ? { search } : {}, { preserveState: true });
    }

    return (
        <WorkspaceLayout title="Members">
            <PageHeader
                title="Members"
                description={`${members.total.toLocaleString()} accounts`}
                actions={
                    <form onSubmit={submit}>
                        <Input
                            type="search"
                            placeholder="Search name or email"
                            value={search}
                            onChange={(event) => setSearch(event.target.value)}
                            className="w-64"
                        />
                    </form>
                }
            />

            <Card className="py-0">
                <CardContent className="overflow-x-auto px-0">
                    <table className="w-full text-sm">
                        <thead className="border-b text-left text-muted-foreground">
                            <tr>
                                <th className="px-4 py-3 font-medium">Name</th>
                                <th className="px-4 py-3 font-medium">Email</th>
                                <th className="px-4 py-3 font-medium">Status</th>
                                <th className="px-4 py-3 font-medium">Joined</th>
                                <th className="px-4 py-3 font-medium">Last seen</th>
                            </tr>
                        </thead>
                        <tbody className="divide-y">
                            {members.data.map((member) => (
                                <tr key={member.id}>
                                    <td className="px-4 py-3 font-medium">
                                        <Link href={`/app-splash/members/${member.id}`} className="hover:underline">
                                            {member.name}
                                        </Link>
                                    </td>
                                    <td className="px-4 py-3">
                                        {member.email}
                                        {!member.email_verified_at && (
                                            <Badge variant="outline" className="ml-2">
                                                Unverified
                                            </Badge>
                                        )}
                                    </td>
                                    <td className="px-4 py-3">
                                        <Badge variant={member.status === 'active' ? 'secondary' : 'destructive'}>
                                            {member.status.replace('_', ' ')}
                                        </Badge>
                                    </td>
                                    <td className="px-4 py-3 text-muted-foreground">{formatDate(member.created_at)}</td>
                                    <td className="px-4 py-3 text-muted-foreground">
                                        {member.last_seen_at ? formatDate(member.last_seen_at) : 'Never'}
                                    </td>
                                </tr>
                            ))}
                            {members.data.length === 0 && (
                                <tr>
                                    <td colSpan={5} className="px-4 py-8 text-center text-muted-foreground">
                                        No members found.
                                    </td>
                                </tr>
                            )}
                        </tbody>
                    </table>
                </CardContent>
            </Card>

            <Pagination page={members} />
        </WorkspaceLayout>
    );
}
