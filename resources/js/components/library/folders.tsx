import { useForm } from '@inertiajs/react';
import { Folder, FolderOpen, FolderPlus, Layers } from 'lucide-react';
import type { FormEvent, ReactNode } from 'react';

import { Field } from '@/components/field';
import { VisibilityFields, selectClass, type Audience } from '@/components/library/visibility-fields';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { cn } from '@/lib/utils';
import type { LibraryFolder } from '@/types';

/** The folder tree down the side of a library, with "everything" at the top. */
export function FolderList({
    folders,
    current,
    allLabel,
    onBrowse,
    onNewFolder,
}: {
    folders: LibraryFolder[];
    current: number | null;
    allLabel: string;
    onBrowse: (folder: number | null) => void;
    onNewFolder?: () => void;
}) {
    return (
        <aside className="grid content-start gap-1 text-sm">
            <FolderLink active={current === null} depth={0} onClick={() => onBrowse(null)}>
                <Layers className="size-4" /> {allLabel}
            </FolderLink>
            {folders.map((folder) => (
                <FolderLink
                    key={folder.id}
                    active={folder.id === current}
                    depth={folder.label.match(/— /g)?.length ?? 0}
                    onClick={() => onBrowse(folder.id)}
                >
                    {folder.id === current ? <FolderOpen className="size-4" /> : <Folder className="size-4" />}
                    <span className="truncate">{folder.name}</span>
                    {folder.shared && (
                        <Badge variant="outline" className="ml-auto px-1 text-[10px]">
                            Shared
                        </Badge>
                    )}
                </FolderLink>
            ))}
            {onNewFolder && (
                <Button variant="ghost" size="sm" className="mt-2 justify-start" onClick={onNewFolder}>
                    <FolderPlus /> New folder
                </Button>
            )}
        </aside>
    );
}

function FolderLink({
    active,
    depth,
    onClick,
    children,
}: {
    active: boolean;
    depth: number;
    onClick: () => void;
    children: ReactNode;
}) {
    return (
        <button
            type="button"
            onClick={onClick}
            style={{ paddingLeft: `${0.75 + depth * 0.875}rem` }}
            className={cn(
                'flex items-center gap-2 rounded-md py-1.5 pr-2 text-left hover:bg-accent',
                active && 'bg-accent font-medium',
            )}
        >
            {children}
        </button>
    );
}

export function MoveDialog({
    ids,
    url,
    noun,
    folders,
    current,
    onClose,
    onMoved,
}: {
    ids: number[];
    url: string;
    noun: string;
    folders: LibraryFolder[];
    current: number | null;
    onClose: () => void;
    onMoved: () => void;
}) {
    const form = useForm({ ids, folder_id: current ? String(current) : '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(url, {
            preserveScroll: true,
            onSuccess: () => {
                onMoved();
                onClose();
            },
        });
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>
                            Move {ids.length} {noun}(s)
                        </DialogTitle>
                    </DialogHeader>
                    <Field label="Move to" htmlFor="folder_id" error={form.errors.folder_id}>
                        <select
                            id="folder_id"
                            value={form.data.folder_id}
                            onChange={(event) => form.setData('folder_id', event.target.value)}
                            className={selectClass}
                        >
                            <option value="">Library root</option>
                            {folders.map((folder) => (
                                <option key={folder.id} value={folder.id}>
                                    {folder.label}
                                </option>
                            ))}
                        </select>
                    </Field>
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" disabled={form.processing}>
                            Move
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}

export function FolderDialog({
    folder,
    url,
    folders,
    current,
    isAdmin,
    onClose,
}: {
    folder: LibraryFolder | null;
    /** The folders collection, such as `/app/image-folders`. */
    url: string;
    folders: LibraryFolder[];
    current: number | null;
    isAdmin: boolean;
    onClose: () => void;
}) {
    const currentFolder = folders.find((candidate) => candidate.id === current);
    const form = useForm({
        name: folder?.name ?? '',
        parent_id: folder ? '' : current ? String(current) : '',
        shared: folder?.shared ?? currentFolder?.shared ?? false,
        visibility: folder?.visibility ?? 'private',
        visible_to_type: (folder?.visible_to_type ?? '') as Audience,
    });
    const parents = folders.filter((candidate) => candidate.shared === form.data.shared);

    function submit(event: FormEvent) {
        event.preventDefault();

        if (folder) {
            form.put(`${url}/${folder.id}`, { preserveScroll: true, onSuccess: onClose });
        } else {
            form.post(url, { onSuccess: onClose });
        }
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>{folder ? 'Edit folder' : 'New folder'}</DialogTitle>
                    </DialogHeader>
                    <Field label="Name" htmlFor="folder_name" error={form.errors.name}>
                        <Input
                            id="folder_name"
                            value={form.data.name}
                            onChange={(event) => form.setData('name', event.target.value)}
                            required
                        />
                    </Field>
                    {!folder && isAdmin && (
                        <Label className="font-normal">
                            <Checkbox
                                checked={form.data.shared}
                                onCheckedChange={(checked) =>
                                    form.setData({ ...form.data, shared: checked === true, parent_id: '' })
                                }
                            />
                            Shared: owned by the site rather than by me
                        </Label>
                    )}
                    {!folder && (
                        <Field label="Inside" htmlFor="parent_id" error={form.errors.parent_id}>
                            <select
                                id="parent_id"
                                value={form.data.parent_id}
                                onChange={(event) => form.setData('parent_id', event.target.value)}
                                className={selectClass}
                            >
                                <option value="">Library root</option>
                                {parents.map((candidate) => (
                                    <option key={candidate.id} value={candidate.id}>
                                        {candidate.label}
                                    </option>
                                ))}
                            </select>
                        </Field>
                    )}
                    {isAdmin && (
                        <VisibilityFields
                            idPrefix="folder"
                            noun="folder"
                            visibility={form.data.visibility}
                            audience={form.data.visible_to_type}
                            onVisibility={(value) => form.setData('visibility', value)}
                            onAudience={(value) => form.setData('visible_to_type', value)}
                            errors={form.errors}
                        />
                    )}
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
