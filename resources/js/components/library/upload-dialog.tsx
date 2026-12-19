import { FolderUp, Upload } from 'lucide-react';
import { useRef, useState, type DragEvent } from 'react';

import { Field } from '@/components/field';
import {
    filesFromDrop,
    isAcceptable,
    sendInBatches,
    summarise,
    type QueuedFile,
    type UploadTally,
} from '@/components/library/batches';
import { VisibilityFields, selectClass, type Audience } from '@/components/library/visibility-fields';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { Label } from '@/components/ui/label';
import { cn } from '@/lib/utils';
import type { LibraryFolder, MediaVisibility } from '@/types';

/**
 * Upload pictures, or (for administrators) import whole folders. The settings are chosen once,
 * before anything is sent, and every batch carries the same ones.
 */
export function UploadDialog({
    mode,
    base,
    folders,
    currentFolder,
    maxSize,
    remaining,
    isAdmin,
    onDone,
    onClose,
}: {
    mode: 'upload' | 'import';
    base: string;
    folders: LibraryFolder[];
    currentFolder: number | null;
    maxSize: number;
    remaining: number | null;
    isAdmin: boolean;
    onDone: (tally: UploadTally) => void;
    onClose: () => void;
}) {
    const importing = mode === 'import';
    const input = useRef<HTMLInputElement>(null);
    const [queue, setQueue] = useState<QueuedFile[]>([]);
    const [refused, setRefused] = useState(0);
    const [folderId, setFolderId] = useState(currentFolder ? String(currentFolder) : '');
    const [visibility, setVisibility] = useState<MediaVisibility>(importing ? 'public' : 'private');
    const [audience, setAudience] = useState<Audience>('');
    const [shared, setShared] = useState(importing);
    const [keepStructure, setKeepStructure] = useState(true);
    const [dragging, setDragging] = useState(false);
    const [sent, setSent] = useState<number | null>(null);
    const [result, setResult] = useState<string>();

    const parentOptions = folders.filter((folder) => !importing || folder.shared === shared);

    function choose(files: QueuedFile[]) {
        const accepted = files.filter(({ file }) => isAcceptable(file, maxSize));

        setQueue(accepted);
        setRefused(files.length - accepted.length);
        setResult(undefined);
    }

    async function drop(event: DragEvent) {
        event.preventDefault();
        setDragging(false);

        choose(
            importing
                ? await filesFromDrop(event.dataTransfer.items)
                : Array.from(event.dataTransfer.files).map((file) => ({ file })),
        );
    }

    async function send() {
        const fields: Record<string, string> = { visibility };

        if (folderId) fields.folder_id = folderId;
        if (visibility === 'type' && audience) fields.visible_to_type = audience;
        if (importing && shared) fields.shared = '1';

        const files = importing && !keepStructure ? queue.map(({ file }) => ({ file })) : queue;

        setSent(0);
        const tally = await sendInBatches(`${base}/images`, files, fields, setSent);
        tally.rejected += refused;
        setSent(null);
        setQueue([]);
        setRefused(0);
        setResult(summarise(tally, maxSize, importing ? 'imported' : 'uploaded'));
        onDone(tally);
    }

    const busy = sent !== null;

    return (
        <Dialog open onOpenChange={(open) => !open && !busy && onClose()}>
            <DialogContent className="sm:max-w-xl">
                <DialogHeader>
                    <DialogTitle>{importing ? 'Import folders' : 'Upload images'}</DialogTitle>
                    <DialogDescription>
                        JPEG, PNG or WebP, up to {maxSize.toLocaleString()} KB each.
                        {remaining !== null && ` You can add ${remaining} more.`}
                        {importing && ' Each folder becomes a library folder; one already there is reused.'}
                    </DialogDescription>
                </DialogHeader>

                <div
                    onDragOver={(event) => {
                        event.preventDefault();
                        setDragging(true);
                    }}
                    onDragLeave={() => setDragging(false)}
                    onDrop={drop}
                    className={cn(
                        'flex flex-col items-center justify-center gap-3 rounded-lg border border-dashed px-6 py-8 text-center text-sm transition-colors',
                        dragging && 'border-primary bg-primary/5',
                    )}
                >
                    {importing ? <FolderUp className="size-6" /> : <Upload className="size-6" />}
                    <p className="text-muted-foreground">
                        {queue.length > 0
                            ? `${queue.length} image(s) ready${refused > 0 ? `, ${refused} left out` : ''}.`
                            : `Drop ${importing ? 'folders' : 'images'} here, or`}
                    </p>
                    <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        disabled={busy}
                        onClick={() => input.current?.click()}
                    >
                        {importing ? 'Choose a folder' : 'Choose images'}
                    </Button>
                    <input
                        ref={input}
                        type="file"
                        className="hidden"
                        multiple
                        accept="image/jpeg,image/png,image/webp"
                        {...(importing ? { webkitdirectory: '', directory: '' } : {})}
                        onChange={(event) =>
                            choose(
                                Array.from(event.target.files ?? []).map((file) => ({
                                    file,
                                    path: importing ? file.webkitRelativePath : undefined,
                                })),
                            )
                        }
                    />
                </div>

                <fieldset disabled={busy} className="grid gap-4">
                    {importing && (
                        <Label className="font-normal">
                            <Checkbox
                                checked={shared}
                                onCheckedChange={(checked) => {
                                    setShared(checked === true);
                                    setFolderId('');
                                }}
                            />
                            Make the folders shared, owned by the site rather than by me
                        </Label>
                    )}
                    <Field label={importing ? 'Import into' : 'Folder'} htmlFor="upload_folder">
                        <select
                            id="upload_folder"
                            value={folderId}
                            onChange={(event) => setFolderId(event.target.value)}
                            className={selectClass}
                        >
                            <option value="">Library root</option>
                            {parentOptions.map((folder) => (
                                <option key={folder.id} value={folder.id}>
                                    {folder.label}
                                </option>
                            ))}
                        </select>
                    </Field>
                    {isAdmin && (
                        <VisibilityFields
                            idPrefix="upload"
                            noun="image"
                            visibility={visibility}
                            audience={audience}
                            onVisibility={setVisibility}
                            onAudience={setAudience}
                        />
                    )}
                    {importing && (
                        <Label className="font-normal">
                            <Checkbox
                                checked={keepStructure}
                                onCheckedChange={(checked) => setKeepStructure(checked === true)}
                            />
                            Keep the folder structure
                        </Label>
                    )}
                </fieldset>

                {busy && (
                    <div className="grid gap-1 text-sm">
                        <div className="h-1.5 overflow-hidden rounded-full bg-muted">
                            <div
                                className="h-full bg-primary transition-all"
                                style={{ width: `${(sent / Math.max(queue.length, 1)) * 100}%` }}
                            />
                        </div>
                        <p className="text-muted-foreground">
                            Sent {sent} of {queue.length}…
                        </p>
                    </div>
                )}
                {result && <p className="text-sm">{result}</p>}

                <DialogFooter>
                    <Button type="button" variant="outline" disabled={busy} onClick={onClose}>
                        {result ? 'Done' : 'Cancel'}
                    </Button>
                    <Button
                        type="button"
                        disabled={busy || queue.length === 0 || (visibility === 'type' && !audience)}
                        onClick={send}
                    >
                        {importing ? 'Import' : 'Upload'}
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
}
