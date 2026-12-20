import { useForm, usePage } from '@inertiajs/react';
import { ListPlus, Pencil, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { ConfirmDialog } from '@/components/confirm-dialog';
import { Field } from '@/components/field';
import { selectClass } from '@/components/library/visibility-fields';
import { ImportDialog } from '@/components/import-dialog';
import { PageHeader } from '@/components/page-header';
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
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type BlogCategory, type SharedProps } from '@/types';

type Row = BlogCategory & { posts_count: number };

const url = '/app-splash/categories';

export default function Categories({ categories, nextOrder }: { categories: Row[]; nextOrder: number }) {
    const { gates } = usePage<SharedProps>().props.auth;
    const access = gates['content.categories'];
    const [editing, setEditing] = useState<Row | 'new' | null>(null);
    const [batch, setBatch] = useState(false);

    // Children listed under their parent, so the one level of nesting reads at a glance.
    const parents = categories.filter((category) => !category.parent_id);
    const ordered = [
        ...parents.flatMap((parent) => [parent, ...categories.filter((child) => child.parent_id === parent.id)]),
        ...categories.filter(
            (category) => category.parent_id && !parents.some((parent) => parent.id === category.parent_id),
        ),
    ];

    return (
        <WorkspaceLayout title="Categories">
            <PageHeader
                title="Categories"
                description="How the blog is filed. A category with posts can't be deleted until they move."
                actions={
                    covers(access, 'create') && (
                        <>
                            <ImportDialog
                                url="/app-splash/categories/import"
                                subject="categories"
                                columns={['name']}
                                optional={['description', 'order', 'parent']}
                            />
                            <Button variant="outline" onClick={() => setBatch(true)}>
                                <ListPlus /> Add several
                            </Button>
                            <Button onClick={() => setEditing('new')}>
                                <Plus /> New category
                            </Button>
                        </>
                    )
                }
            />

            <Card>
                <CardContent className="divide-y p-0">
                    {ordered.length === 0 && (
                        <p className="px-6 py-10 text-center text-sm text-muted-foreground">No categories yet.</p>
                    )}
                    {ordered.map((category) => (
                        <div key={category.id} className="flex items-center gap-3 px-6 py-3">
                            <div className={category.parent_id ? 'flex-1 pl-6' : 'flex-1'}>
                                <p className="font-medium">{category.name}</p>
                                <p className="text-xs text-muted-foreground">
                                    /{category.slug} · {category.posts_count} post
                                    {category.posts_count === 1 ? '' : 's'} · order {category.flow_order}
                                </p>
                            </div>
                            {!category.is_active && <Badge variant="outline">Hidden</Badge>}
                            {covers(access, 'modify') && (
                                <Button
                                    size="icon"
                                    variant="ghost"
                                    aria-label={`Edit ${category.name}`}
                                    onClick={() => setEditing(category)}
                                >
                                    <Pencil />
                                </Button>
                            )}
                            {covers(access, 'full') && (
                                <ConfirmDialog
                                    trigger={
                                        <Button size="icon" variant="ghost" aria-label={`Delete ${category.name}`}>
                                            <Trash2 />
                                        </Button>
                                    }
                                    title={`Delete “${category.name}”?`}
                                    consequence="Its sub-categories move up a level. A category that still has posts is refused."
                                    href={`${url}/${category.id}`}
                                />
                            )}
                        </div>
                    ))}
                </CardContent>
            </Card>

            {editing && (
                <CategoryDialog
                    category={editing === 'new' ? null : editing}
                    parents={parents.filter((parent) => editing === 'new' || parent.id !== editing.id)}
                    nextOrder={nextOrder}
                    onClose={() => setEditing(null)}
                />
            )}
            <BatchDialog open={batch} onOpenChange={setBatch} />
        </WorkspaceLayout>
    );
}

function CategoryDialog({
    category,
    parents,
    nextOrder,
    onClose,
}: {
    category: Row | null;
    parents: Row[];
    nextOrder: number;
    onClose: () => void;
}) {
    const form = useForm({
        name: category?.name ?? '',
        parent_id: category?.parent_id ? String(category.parent_id) : '',
        description: category?.description ?? '',
        flow_order: category?.flow_order ?? nextOrder,
        is_active: category?.is_active ?? true,
    });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        form.transform((data) => ({ ...data, parent_id: data.parent_id ? Number(data.parent_id) : null }));
        const options = { preserveScroll: true, onSuccess: onClose };

        if (category) {
            form.put(`${url}/${category.id}`, options);
        } else {
            form.post(url, options);
        }
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>{category ? 'Edit category' : 'New category'}</DialogTitle>
                    </DialogHeader>
                    <Field label="Name" htmlFor="name" error={form.errors.name}>
                        <Input
                            id="name"
                            value={form.data.name}
                            onChange={(event) => form.setData('name', event.target.value)}
                            required
                        />
                    </Field>
                    <Field label="Parent" htmlFor="parent_id" error={form.errors.parent_id}>
                        <select
                            id="parent_id"
                            className={selectClass}
                            value={form.data.parent_id}
                            onChange={(event) => form.setData('parent_id', event.target.value)}
                        >
                            <option value="">None: a top-level category</option>
                            {parents.map((parent) => (
                                <option key={parent.id} value={parent.id}>
                                    {parent.name}
                                </option>
                            ))}
                        </select>
                    </Field>
                    <Field label="Description" htmlFor="description" error={form.errors.description}>
                        <Textarea
                            id="description"
                            rows={3}
                            value={form.data.description}
                            onChange={(event) => form.setData('description', event.target.value)}
                        />
                    </Field>
                    <Field label="Order" htmlFor="flow_order" error={form.errors.flow_order} hint="Lower comes first.">
                        <Input
                            id="flow_order"
                            type="number"
                            min={0}
                            value={form.data.flow_order}
                            onChange={(event) => form.setData('flow_order', Number(event.target.value))}
                        />
                    </Field>
                    <Label htmlFor="is_active" className="font-normal">
                        <Checkbox
                            id="is_active"
                            checked={form.data.is_active}
                            onCheckedChange={(checked) => form.setData('is_active', checked === true)}
                        />
                        Shown on the blog
                    </Label>
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" disabled={form.processing}>
                            Save category
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}

function BatchDialog({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
    const form = useForm({ names: '' });

    return (
        <Dialog open={open} onOpenChange={onOpenChange}>
            <DialogContent>
                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        form.post('/app-splash/category-batches', {
                            preserveScroll: true,
                            onSuccess: () => {
                                form.reset();
                                onOpenChange(false);
                            },
                        });
                    }}
                    className="grid gap-5"
                >
                    <DialogHeader>
                        <DialogTitle>Add several categories</DialogTitle>
                        <DialogDescription>
                            One per line, or separated by commas. Names already here are skipped.
                        </DialogDescription>
                    </DialogHeader>
                    <Field label="Names" htmlFor="names" error={form.errors.names}>
                        <Textarea
                            id="names"
                            rows={6}
                            value={form.data.names}
                            onChange={(event) => form.setData('names', event.target.value)}
                            required
                        />
                    </Field>
                    <DialogFooter>
                        <Button type="submit" disabled={form.processing}>
                            Add categories
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}
