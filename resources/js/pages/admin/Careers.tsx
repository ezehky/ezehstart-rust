import { router, useForm, usePage } from '@inertiajs/react';
import { ArrowDown, ArrowUp, ExternalLink, Pencil, Plus, Trash2 } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import { ConfirmDialog } from '@/components/confirm-dialog';
import { Field } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type SharedProps } from '@/types';

interface Opening {
    id: number;
    slug: string;
    title: string;
    department: string;
    department_label: string;
    team: string | null;
    location: string;
    employment_type: string;
    employment_type_label: string;
    summary: string;
    is_active: boolean;
    applications: number;
}

interface Option {
    value: string;
    label: string;
}

const url = '/app-splash/careers';

const selectClass =
    'flex h-9 w-full rounded-md border border-input bg-transparent px-3 text-sm shadow-xs outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50';

export default function Careers({
    openings,
    departments,
    employmentTypes,
}: {
    openings: Opening[];
    departments: Option[];
    employmentTypes: Option[];
}) {
    const { gates } = usePage<SharedProps>().props.auth;
    const access = gates['website.careers'];
    const [editing, setEditing] = useState<Opening | 'new' | null>(null);

    function move(index: number, offset: number) {
        const ids = openings.map((opening) => opening.id);
        [ids[index], ids[index + offset]] = [ids[index + offset], ids[index]];
        router.put(`${url}/order`, { ids }, { preserveScroll: true });
    }

    return (
        <WorkspaceLayout title="Careers">
            <PageHeader
                title="Careers"
                description="The open roles on /careers, in the order shown there. Applications arrive under Enquiries."
                actions={
                    covers(access, 'create') && (
                        <Button onClick={() => setEditing('new')}>
                            <Plus /> Add role
                        </Button>
                    )
                }
            />

            <Card>
                <CardContent>
                    {openings.length === 0 ? (
                        <p className="text-sm text-muted-foreground">
                            No roles yet. The careers page says there are none open until one is added.
                        </p>
                    ) : (
                        <ol className="divide-y rounded-md border">
                            {openings.map((opening, index) => (
                                <li key={opening.id} className="flex flex-wrap items-center gap-3 px-4 py-3">
                                    <div className="grid flex-1 gap-0.5">
                                        <span className="flex flex-wrap items-center gap-2 font-medium">
                                            {opening.title}
                                            {!opening.is_active && <Badge variant="outline">Closed</Badge>}
                                        </span>
                                        <span className="text-sm text-muted-foreground">
                                            {opening.department_label} · {opening.location} ·{' '}
                                            {opening.employment_type_label} ·{' '}
                                            {opening.applications === 1
                                                ? '1 application'
                                                : `${opening.applications} applications`}
                                        </span>
                                    </div>
                                    {opening.is_active && (
                                        <Button asChild size="icon" variant="ghost" aria-label="Open the Apply link">
                                            <a href={`/contact?role=${opening.slug}`} target="_blank" rel="noreferrer">
                                                <ExternalLink />
                                            </a>
                                        </Button>
                                    )}
                                    {covers(access, 'modify') && (
                                        <>
                                            <Button
                                                size="icon"
                                                variant="ghost"
                                                aria-label="Move up"
                                                disabled={index === 0}
                                                onClick={() => move(index, -1)}
                                            >
                                                <ArrowUp />
                                            </Button>
                                            <Button
                                                size="icon"
                                                variant="ghost"
                                                aria-label="Move down"
                                                disabled={index === openings.length - 1}
                                                onClick={() => move(index, 1)}
                                            >
                                                <ArrowDown />
                                            </Button>
                                            <Button
                                                size="icon"
                                                variant="ghost"
                                                aria-label="Edit"
                                                onClick={() => setEditing(opening)}
                                            >
                                                <Pencil />
                                            </Button>
                                        </>
                                    )}
                                    {covers(access, 'full') && (
                                        <ConfirmDialog
                                            trigger={
                                                <Button size="icon" variant="ghost" aria-label="Delete">
                                                    <Trash2 />
                                                </Button>
                                            }
                                            title="Delete this role?"
                                            consequence={`“${opening.title}” comes off the careers page for good. Its applications are kept as open applications. Close the role instead to keep it.`}
                                            href={`${url}/${opening.id}`}
                                        />
                                    )}
                                </li>
                            ))}
                        </ol>
                    )}
                </CardContent>
            </Card>

            {editing && (
                <OpeningDialog
                    opening={editing === 'new' ? null : editing}
                    departments={departments}
                    employmentTypes={employmentTypes}
                    onClose={() => setEditing(null)}
                />
            )}
        </WorkspaceLayout>
    );
}

function OpeningDialog({
    opening,
    departments,
    employmentTypes,
    onClose,
}: {
    opening: Opening | null;
    departments: Option[];
    employmentTypes: Option[];
    onClose: () => void;
}) {
    const form = useForm({
        title: opening?.title ?? '',
        department: opening?.department ?? departments[0]?.value ?? '',
        team: opening?.team ?? '',
        location: opening?.location ?? '',
        employment_type: opening?.employment_type ?? employmentTypes[0]?.value ?? '',
        summary: opening?.summary ?? '',
        is_active: opening?.is_active ?? true,
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        const options = { preserveScroll: true, onSuccess: onClose };

        if (opening) {
            form.put(`${url}/${opening.id}`, options);
        } else {
            form.post(url, options);
        }
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent className="sm:max-w-2xl">
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>{opening ? 'Edit role' : 'Add a role'}</DialogTitle>
                    </DialogHeader>
                    <Field label="Title" htmlFor="title" error={form.errors.title}>
                        <Input
                            id="title"
                            value={form.data.title}
                            onChange={(event) => form.setData('title', event.target.value)}
                            placeholder="e.g. Senior backend engineer"
                            required
                        />
                    </Field>
                    <div className="grid gap-5 sm:grid-cols-2">
                        <Field label="Department" htmlFor="department" error={form.errors.department}>
                            <select
                                id="department"
                                value={form.data.department}
                                onChange={(event) => form.setData('department', event.target.value)}
                                className={selectClass}
                            >
                                {departments.map((option) => (
                                    <option key={option.value} value={option.value}>
                                        {option.label}
                                    </option>
                                ))}
                            </select>
                        </Field>
                        <Field label="Team" htmlFor="team" error={form.errors.team} hint="Optional.">
                            <Input
                                id="team"
                                value={form.data.team}
                                onChange={(event) => form.setData('team', event.target.value)}
                                placeholder="e.g. Payments"
                            />
                        </Field>
                        <Field label="Location" htmlFor="location" error={form.errors.location}>
                            <Input
                                id="location"
                                value={form.data.location}
                                onChange={(event) => form.setData('location', event.target.value)}
                                placeholder="e.g. Lagos or remote"
                                required
                            />
                        </Field>
                        <Field label="Type" htmlFor="employment_type" error={form.errors.employment_type}>
                            <select
                                id="employment_type"
                                value={form.data.employment_type}
                                onChange={(event) => form.setData('employment_type', event.target.value)}
                                className={selectClass}
                            >
                                {employmentTypes.map((option) => (
                                    <option key={option.value} value={option.value}>
                                        {option.label}
                                    </option>
                                ))}
                            </select>
                        </Field>
                    </div>
                    <Field
                        label="Summary"
                        htmlFor="summary"
                        error={form.errors.summary}
                        hint="A few lines on the role, up to 600 characters."
                    >
                        <Textarea
                            id="summary"
                            value={form.data.summary}
                            onChange={(event) => form.setData('summary', event.target.value)}
                            rows={5}
                            maxLength={600}
                            required
                        />
                    </Field>
                    <Label className="font-normal">
                        <Checkbox
                            checked={form.data.is_active}
                            onCheckedChange={(checked) => form.setData('is_active', checked === true)}
                        />
                        Open: show it on the careers page and the contact form
                    </Label>
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" disabled={form.processing}>
                            Save
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}
