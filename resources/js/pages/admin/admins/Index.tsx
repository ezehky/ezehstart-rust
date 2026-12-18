import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { InputError } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Pagination } from '@/components/pagination';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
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
import { covers, type Paginated, type Role, type SharedProps, type User } from '@/types';

type Admin = User & { roles: Role[] };

export default function Index({ admins, roles }: { admins: Paginated<Admin>; roles: Role[] }) {
    const { gates } = usePage<SharedProps>().props.auth;

    return (
        <WorkspaceLayout title="Administrators">
            <PageHeader
                title="Administrators"
                description="Accounts that sign in to this workspace, and the roles they hold."
            />

            <Card className="py-0">
                <CardContent className="divide-y px-0">
                    {admins.data.map((admin) => (
                        <div key={admin.id} className="flex flex-wrap items-center gap-3 px-4 py-4">
                            <div className="grid flex-1">
                                <Link href={`/app-splash/admins/${admin.id}`} className="font-medium hover:underline">
                                    {admin.name}
                                </Link>
                                <span className="text-sm text-muted-foreground">{admin.email}</span>
                            </div>
                            <div className="flex flex-wrap gap-1">
                                {admin.roles.length === 0 && (
                                    <span className="text-sm text-muted-foreground">No roles</span>
                                )}
                                {admin.roles.map((role) => (
                                    <Badge key={role.id} variant="secondary">
                                        {role.name}
                                    </Badge>
                                ))}
                            </div>
                            {covers(gates['users.admins'], 'modify') && <ManageRoles admin={admin} roles={roles} />}
                        </div>
                    ))}
                </CardContent>
            </Card>

            <Pagination page={admins} />
        </WorkspaceLayout>
    );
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
                <Button variant="outline" size="sm">
                    Manage roles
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
