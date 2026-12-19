import { router } from '@inertiajs/react';

/** Ten files a request: a long upload goes up in turns rather than as one request that times out. */
export const BATCH_SIZE = 10;

export const ACCEPTED_TYPES = ['image/jpeg', 'image/png', 'image/webp'];

export interface QueuedFile {
    file: File;
    /** Where the file sat on disk, for a folder import: `Holiday/Beach/sea.jpg`. */
    path?: string;
}

export interface UploadTally {
    stored: number[];
    skipped: number;
    rejected: number;
    folders: number[];
    failed: boolean;
}

interface BatchResult {
    stored: number[];
    skipped: number;
    rejected: number;
    folders: number[];
}

/** Files the server would turn away anyway, caught before they're sent. */
export function isAcceptable(file: File, maxKilobytes: number) {
    return ACCEPTED_TYPES.includes(file.type) && file.size <= maxKilobytes * 1024;
}

/**
 * Send the queue in batches, adding up what the server reports for each. Stops early once the quota
 * is spent, since every later file would only be skipped too.
 */
export async function sendInBatches(
    url: string,
    queue: QueuedFile[],
    fields: Record<string, string>,
    onProgress: (sent: number) => void,
): Promise<UploadTally> {
    const tally: UploadTally = { stored: [], skipped: 0, rejected: 0, folders: [], failed: false };

    for (let start = 0; start < queue.length; start += BATCH_SIZE) {
        const batch = queue.slice(start, start + BATCH_SIZE);
        const result = await sendBatch(url, batch, fields);

        if (!result) {
            tally.failed = true;
            break;
        }

        tally.stored.push(...result.stored);
        tally.skipped += result.skipped;
        tally.rejected += result.rejected;
        tally.folders = [...new Set([...tally.folders, ...result.folders])];
        onProgress(Math.min(start + BATCH_SIZE, queue.length));

        if (result.skipped > 0) {
            tally.skipped += queue.length - (start + batch.length);
            break;
        }
    }

    return tally;
}

function sendBatch(url: string, batch: QueuedFile[], fields: Record<string, string>): Promise<BatchResult | null> {
    const data = new FormData();

    for (const [key, value] of Object.entries(fields)) {
        data.append(key, value);
    }

    for (const { file, path } of batch) {
        data.append('files[]', file);

        if (path !== undefined) {
            data.append('paths[]', path);
        }
    }

    return new Promise((resolve) => {
        let result: BatchResult | null = null;

        router.post(url, data, {
            preserveScroll: true,
            preserveState: true,
            onSuccess: (page) => {
                const upload = (page.flash as Record<string, unknown> | undefined)?.upload as BatchResult | undefined;
                result = upload ?? { stored: [], skipped: 0, rejected: 0, folders: [] };
            },
            onFinish: () => resolve(result),
        });
    });
}

/** Every file inside dropped folders, with the path each had, so the tree can be rebuilt. */
export async function filesFromDrop(items: DataTransferItemList): Promise<QueuedFile[]> {
    const entries = Array.from(items)
        .map((item) => item.webkitGetAsEntry())
        .filter((entry): entry is FileSystemEntry => entry !== null);

    const files: QueuedFile[] = [];

    for (const entry of entries) {
        files.push(...(await walk(entry)));
    }

    return files;
}

async function walk(entry: FileSystemEntry): Promise<QueuedFile[]> {
    if (entry.isFile) {
        const file = await new Promise<File>((resolve, reject) => (entry as FileSystemFileEntry).file(resolve, reject));

        return [{ file, path: entry.fullPath.replace(/^\//, '') }];
    }

    const reader = (entry as FileSystemDirectoryEntry).createReader();
    const children: FileSystemEntry[] = [];

    // readEntries hands back at most a hundred or so at a time, so it's called until it's empty...
    for (;;) {
        const chunk = await new Promise<FileSystemEntry[]>((resolve, reject) => reader.readEntries(resolve, reject));

        if (chunk.length === 0) {
            break;
        }

        children.push(...chunk);
    }

    const nested = await Promise.all(children.map(walk));

    return nested.flat();
}

export function summarise(tally: UploadTally, maxKilobytes: number, noun = 'uploaded') {
    const notes = [
        tally.skipped > 0 ? `${tally.skipped} skipped: the upload limit is full.` : null,
        tally.rejected > 0
            ? `${tally.rejected} not ${noun}: only JPEG, PNG or WebP under ${maxKilobytes.toLocaleString()} KB.`
            : null,
        tally.failed ? 'The upload stopped before the end; what arrived is kept.' : null,
    ].filter(Boolean);

    return [`${tally.stored.length} image(s) ${noun}.`, ...notes].join(' ');
}
