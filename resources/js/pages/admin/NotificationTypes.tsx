import { useForm, usePage } from '@inertiajs/react';
import { Pencil, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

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

interface Row {
    id: number;
    slug: string;
    title: string;
    description: string | null;
    flow_order: number;
    is_active: boolean;
    enabled_by_default: boolean;
    shipped: boolean;
    reaches: number;
}

const url = '/app-splash/notification-types';

export default function NotificationTypes({ types }: { types: Row[] }) {
    const { gates } = usePage<SharedProps>().props.auth;
    const access = gates['config.notification-types'];
    const [editing, setEditing] = useState<Row | 'new' | null>(null);

    return (
        <WorkspaceLayout title="Notification types">
            <PageHeader
                title="Notification types"
                description="The switches members see under Notifications. Switching a type off here stops it for everybody, whatever their own choice."
                actions={
                    covers(access, 'create') && (
                        <Button onClick={() => setEditing('new')}>
                            <Plus /> New type
                        </Button>
                    )
                }
            />

            <Card>
                <CardContent className="divide-y p-0">
                    {types.length === 0 && (
                        <p className="px-6 py-10 text-center text-sm text-muted-foreground">
                            No types yet. Run the seeder to add the built-in ones.
                        </p>
                    )}
                    {types.map((type) => (
                        <div key={type.id} className="flex items-center gap-3 px-6 py-3">
                            <div className="grid flex-1 gap-0.5">
                                <p className="font-medium">{type.title}</p>
                                {type.description && (
                                    <p className="text-sm text-muted-foreground">{type.description}</p>
                                )}
                                <p className="text-xs text-muted-foreground">
                                    {type.slug} · reaches {type.reaches} member{type.reaches === 1 ? '' : 's'} ·{' '}
                                    {type.enabled_by_default ? 'on until switched off' : 'off until switched on'}
                                </p>
                            </div>
                            {type.shipped && <Badge variant="secondary">Built in</Badge>}
                            {!type.is_active && <Badge variant="outline">Off</Badge>}
                            {covers(access, 'modify') && (
                                <Button
                                    size="icon"
                                    variant="ghost"
                                    aria-label={`Edit ${type.title}`}
                                    onClick={() => setEditing(type)}
                                >
                                    <Pencil />
                                </Button>
                            )}
                            {covers(access, 'full') && !type.shipped && (
                                <ConfirmDialog
                                    trigger={
                                        <Button size="icon" variant="ghost" aria-label={`Delete ${type.title}`}>
                                            <Trash2 />
                                        </Button>
                                    }
                                    title={`Delete “${type.title}”?`}
                                    consequence="Every member's choice for this type goes with it, and campaigns sent to it will reach nobody. Switch it off instead to keep the choices."
                                    href={`${url}/${type.id}`}
                                />
                            )}
                        </div>
                    ))}
                </CardContent>
            </Card>

            {editing && (
                <TypeDialog
                    type={editing === 'new' ? null : editing}
                    nextOrder={types.reduce((highest, type) => Math.max(highest, type.flow_order + 1), 0)}
                    onClose={() => setEditing(null)}
                />
            )}
        </WorkspaceLayout>
    );
}

function TypeDialog({ type, nextOrder, onClose }: { type: Row | null; nextOrder: number; onClose: () => void }) {
    const form = useForm({
        title: type?.title ?? '',
        description: type?.description ?? '',
        flow_order: type?.flow_order ?? nextOrder,
        is_active: type?.is_active ?? true,
        enabled_by_default: type?.enabled_by_default ?? false,
    });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        const options = { preserveScroll: true, onSuccess: onClose };

        if (type) {
            form.put(`${url}/${type.id}`, options);
        } else {
            form.post(url, options);
        }
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>{type ? 'Edit notification type' : 'New notification type'}</DialogTitle>
                    </DialogHeader>
                    <Field
                        label="Title"
                        htmlFor="title"
                        error={form.errors.title}
                        hint={
                            type ? `Key: ${type.slug}. The key never changes.` : 'The key is made from the title once.'
                        }
                    >
                        <Input
                            id="title"
                            value={form.data.title}
                            onChange={(event) => form.setData('title', event.target.value)}
                            required
                        />
                    </Field>
                    <Field label="Description" htmlFor="description" error={form.errors.description}>
                        <Textarea
                            id="description"
                            value={form.data.description}
                            onChange={(event) => form.setData('description', event.target.value)}
                            rows={2}
                        />
                    </Field>
                    <Field label="Order" htmlFor="flow_order" error={form.errors.flow_order}>
                        <Input
                            id="flow_order"
                            type="number"
                            min={0}
                            value={form.data.flow_order}
                            onChange={(event) => form.setData('flow_order', Number(event.target.value))}
                        />
                    </Field>
                    <Label className="font-normal">
                        <Checkbox
                            checked={form.data.is_active}
                            onCheckedChange={(checked) => form.setData('is_active', checked === true)}
                        />
                        Offered to members
                    </Label>
                    <Label className="font-normal">
                        <Checkbox
                            checked={form.data.enabled_by_default}
                            onCheckedChange={(checked) => form.setData('enabled_by_default', checked === true)}
                        />
                        On for members who haven't chosen (leave off for marketing)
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
