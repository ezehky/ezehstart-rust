import { Link, useForm } from '@inertiajs/react';

import { Field, InputError } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import WorkspaceLayout from '@/layouts/workspace-layout';
import type { GateAccess, GateMap, Role } from '@/types';

const levels: { value: GateAccess; label: string; description: string }[] = [
    { value: 'none', label: 'No access', description: 'The page is hidden from the sidebar and refused.' },
    { value: 'view', label: 'View', description: 'Read-only. Every write is refused.' },
    { value: 'modify', label: 'Modify', description: 'Edit existing records, but not add or delete.' },
    { value: 'create', label: 'Create', description: 'Add and edit records. Deleting is refused.' },
    { value: 'full', label: 'Full', description: 'Everything the page offers, deleting included.' },
];

export default function RoleForm({
    role,
    catalogue,
}: {
    role: Role | null;
    catalogue: { key: string; label: string }[];
}) {
    const initialGates: GateMap = Object.fromEntries(catalogue.map(({ key }) => [key, role?.gates?.[key] ?? 'none']));

    const form = useForm({
        name: role?.name ?? '',
        description: role?.description ?? '',
        is_active: role?.is_active ?? true,
        gates: initialGates,
    });

    const locked = role?.is_protected ?? false;

    function submit(event: React.FormEvent) {
        event.preventDefault();

        if (role) {
            form.put(`/app-splash/roles/${role.id}`);
        } else {
            form.post('/app-splash/roles');
        }
    }

    return (
        <WorkspaceLayout title={role ? `Edit ${role.name}` : 'New role'}>
            <PageHeader
                title={role ? `Edit ${role.name}` : 'New role'}
                description={locked ? 'This role is protected: only its description can change.' : undefined}
            />

            <form onSubmit={submit} className="grid max-w-3xl gap-6">
                <Card>
                    <CardContent className="grid gap-5">
                        <Field label="Name" htmlFor="name" error={form.errors.name}>
                            <Input
                                id="name"
                                value={form.data.name}
                                onChange={(event) => form.setData('name', event.target.value)}
                                disabled={locked}
                                required
                            />
                        </Field>

                        <Field label="Description" htmlFor="description" error={form.errors.description}>
                            <Textarea
                                id="description"
                                rows={2}
                                value={form.data.description}
                                onChange={(event) => form.setData('description', event.target.value)}
                            />
                        </Field>

                        <Label htmlFor="is_active" className="font-normal">
                            <Checkbox
                                id="is_active"
                                checked={form.data.is_active}
                                disabled={locked}
                                onCheckedChange={(checked) => form.setData('is_active', checked === true)}
                            />
                            Active. An inactive role keeps its holders but grants nothing.
                        </Label>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Gates</CardTitle>
                        <CardDescription>
                            How far this role reaches into each area. Each level includes the ones before it.
                        </CardDescription>
                    </CardHeader>
                    <CardContent className="divide-y">
                        {catalogue.map(({ key, label }) => (
                            <div key={key} className="flex flex-wrap items-center justify-between gap-3 py-3">
                                <div className="grid">
                                    <span className="text-sm font-medium">{label}</span>
                                    <span className="text-xs text-muted-foreground">
                                        {levels.find((level) => level.value === form.data.gates[key])?.description}
                                    </span>
                                </div>
                                <select
                                    aria-label={`${label} access`}
                                    className="h-9 rounded-md border border-input bg-transparent px-3 text-sm shadow-xs disabled:opacity-50"
                                    value={form.data.gates[key]}
                                    disabled={locked}
                                    onChange={(event) =>
                                        form.setData('gates', {
                                            ...form.data.gates,
                                            [key]: event.target.value as GateAccess,
                                        })
                                    }
                                >
                                    {levels.map((level) => (
                                        <option key={level.value} value={level.value}>
                                            {level.label}
                                        </option>
                                    ))}
                                </select>
                            </div>
                        ))}
                        <InputError message={form.errors.gates} />
                    </CardContent>
                </Card>

                <div className="flex gap-2">
                    <Button type="submit" disabled={form.processing}>
                        {role ? 'Save role' : 'Create role'}
                    </Button>
                    <Button variant="ghost" asChild>
                        <Link href="/app-splash/roles">Cancel</Link>
                    </Button>
                </div>
            </form>
        </WorkspaceLayout>
    );
}
