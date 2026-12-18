import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { InputError } from '@/components/field';
import { formatDate } from '@/components/activity-list';
import { DataTable, SearchFilter, SelectFilter, visitListing, type TableState } from '@/components/data-table';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
    DialogTrigger,
} from '@/components/ui/dialog';
import { Label } from '@/components/ui/label';
import WorkspaceLayout from '@/layouts/workspace-layout';
import {
    covers,
    userStatusLabels,
    type Paginated,
    type Role,
    type SharedProps,
    type User,
    type UserStatus,
} from '@/types';

type Admin = User & { roles: Role[] };

interface Filters {
    search: string | null;
    status: UserStatus | null;
    role: string | null;
    [key: string]: string | null;
}

const url = '/app-splash/admins';

export default function Index({
    admins,
    roles,
    filters,
    stranded,
    table,
}: {
    admins: Paginated<Admin>;
    roles: Role[];
    filters: Filters;
    stranded: number;
    table: TableState;
}) {
    const { gates } = usePage<SharedProps>().props.auth;
    const canManage = covers(gates['users.admins'], 'modify');
    const set = (key: keyof Filters, value: string | null) => visitListing(url, { ...filters, [key]: value }, table);
    const roleOptions: [string, string][] = [
        ['none', 'No live role'],
        ...roles.map((role): [string, string] => [String(role.id), role.name]),
    ];

    return (
        <WorkspaceLayout title="Administrators">
            <PageHeader
                title="Administrators"
                description="Accounts that sign in to this workspace, and the roles they hold."
            />

            {stranded > 0 && filters.role !== 'none' && (
                <div role="status" className="rounded-md border border-amber-500/40 bg-amber-500/10 px-4 py-3 text-sm">
                    {stranded} administrator{stranded === 1 ? ' has' : 's have'} no live role, so they sign in to an
                    empty workspace.{' '}
                    <button
                        type="button"
                        className="font-medium underline underline-offset-4"
                        onClick={() => set('role', 'none')}
                    >
                        Show them
                    </button>
                </div>
            )}

            <DataTable
                table={table}
                page={admins}
                url={url}
                filters={filters}
                subject="administrators"
                dateLabel="Added"
                empty="No administrators match."
                toolbar={
                    <>
                        <SearchFilter
                            value={filters.search}
                            placeholder="Search name or email"
                            onSearch={(value) => set('search', value)}
                        />
                        <SelectFilter
                            label="Role"
                            value={filters.role}
                            options={roleOptions}
                            onChange={(value) => set('role', value)}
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
                    ...(filters.role
                        ? [
                              {
                                  key: 'role',
                                  label: 'Role',
                                  value: roleOptions.find(([value]) => value === filters.role)?.[1] ?? filters.role,
                              },
                          ]
                        : []),
                    ...(filters.status
                        ? [{ key: 'status', label: 'Status', value: userStatusLabels[filters.status] }]
                        : []),
                ]}
                cell={(admin, key) => <AdminCell admin={admin} column={key} roles={roles} canManage={canManage} />}
            />
        </WorkspaceLayout>
    );
}

function AdminCell({
    admin,
    column,
    roles,
    canManage,
}: {
    admin: Admin;
    column: string;
    roles: Role[];
    canManage: boolean;
}) {
    switch (column) {
        case 'name':
            return (
                <Link href={`${url}/${admin.id}`} className="font-medium hover:underline">
                    {admin.name}
                </Link>
            );
        case 'email':
            return admin.email;
        case 'phone_number':
            return admin.phone_number ?? '—';
        case 'roles':
            return (
                <div className="flex flex-wrap items-center gap-1">
                    {admin.roles.length === 0 && <span className="text-muted-foreground">No roles</span>}
                    {admin.roles.map((role) => (
                        <Badge key={role.id} variant={role.is_active ? 'secondary' : 'outline'}>
                            {role.name}
                        </Badge>
                    ))}
                    {canManage && <ManageRoles admin={admin} roles={roles} />}
                </div>
            );
        case 'status':
            return (
                <Badge variant={admin.status === 'active' ? 'secondary' : 'destructive'}>
                    {userStatusLabels[admin.status]}
                </Badge>
            );
        case 'last_seen_at':
            return (
                <span className="text-muted-foreground">
                    {admin.last_seen_at ? formatDate(admin.last_seen_at) : 'Never'}
                </span>
            );
        case 'created_at':
            return <span className="text-muted-foreground">{formatDate(admin.created_at)}</span>;
        default:
            return null;
    }
}

function ManageRoles({ admin, roles }: { admin: Admin; roles: Role[] }) {
    const [open, setOpen] = useState(false);
    const [selected, setSelected] = useState<number[]>(admin.roles.map((role) => role.id));
    const [error, setError] = useState<string>();
    const [processing, setProcessing] = useState(false);

    function toggle(id: number, checked: boolean) {
        setSelected(checked ? [...selected, id] : selected.filter((roleId) => roleId !== id));
    }

    function save() {
        router.put(
            `/app-splash/admins/${admin.id}/roles`,
            { role_ids: selected },
            {
                preserveScroll: true,
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
                onError: (errors) => setError(errors.role_ids),
                onSuccess: () => {
                    setError(undefined);
                    setOpen(false);
                },
            },
        );
    }

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            <DialogTrigger asChild>
                <Button variant="ghost" size="sm" className="h-6 px-2 text-xs">
                    Manage
                </Button>
            </DialogTrigger>
            <DialogContent>
                <DialogHeader>
                    <DialogTitle>Roles for {admin.name}</DialogTitle>
                    <DialogDescription>A second role only ever widens what somebody reaches.</DialogDescription>
                </DialogHeader>

                <div className="grid gap-3">
                    {roles.map((role) => (
                        <Label key={role.id} htmlFor={`role-${admin.id}-${role.id}`} className="font-normal">
                            <Checkbox
                                id={`role-${admin.id}-${role.id}`}
                                checked={selected.includes(role.id)}
                                onCheckedChange={(checked) => toggle(role.id, checked === true)}
                            />
                            {role.name}
                            {!role.is_active && <Badge variant="outline">Inactive</Badge>}
                        </Label>
                    ))}
                    <InputError message={error} />
                </div>

                <DialogFooter>
                    <Button onClick={save} disabled={processing}>
                        Save roles
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
}
