import { Loader2, Search } from 'lucide-react';
import { useEffect, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';

export interface ImageChoice {
    id: number;
    title: string;
    alt_text: string | null;
    url: string;
    width: number | null;
    height: number | null;
}

export interface VideoChoice {
    id: number;
    title: string;
    embed_url: string;
    thumbnail_url: string | null;
}

interface Page<T> {
    data: T[];
    current_page: number;
    last_page: number;
}

/** Pages through a library as JSON, so picking media never reloads the form being written. */
function useChoices<T>(url: string, open: boolean) {
    const [search, setSearch] = useState('');
    const [page, setPage] = useState(1);
    const [result, setResult] = useState<Page<T> | null>(null);
    const [loading, setLoading] = useState(false);

    useEffect(() => {
        if (!open) {
            return;
        }

        const controller = new AbortController();
        const timer = setTimeout(() => {
            setLoading(true);
            const query = new URLSearchParams({ page: String(page), ...(search ? { search } : {}) });

            fetch(`${url}?${query}`, { headers: { Accept: 'application/json' }, signal: controller.signal })
                .then((response) => (response.ok ? response.json() : null))
                .then((body: Page<T> | null) => setResult(body))
                .catch(() => {})
                .finally(() => setLoading(false));
        }, 250);

        return () => {
            clearTimeout(timer);
            controller.abort();
        };
    }, [url, open, search, page]);

    return {
        search,
        setSearch: (value: string) => {
            setSearch(value);
            setPage(1);
        },
        page,
        setPage,
        result,
        loading,
    };
}

function Picker<T extends { id: number; title: string }>({
    open,
    onOpenChange,
    title,
    description,
    url,
    empty,
    tile,
    onPick,
}: {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    title: string;
    description: string;
    url: string;
    empty: string;
    tile: (choice: T) => React.ReactNode;
    onPick: (choice: T) => void;
}) {
    const choices = useChoices<T>(url, open);
    const items = choices.result?.data ?? [];

    return (
        <Dialog open={open} onOpenChange={onOpenChange}>
            <DialogContent className="sm:max-w-3xl">
                <DialogHeader>
                    <DialogTitle>{title}</DialogTitle>
                    <DialogDescription>{description}</DialogDescription>
                </DialogHeader>

                <div className="relative">
                    <Search className="absolute top-2.5 left-2.5 size-4 text-muted-foreground" />
                    <Input
                        className="pl-8"
                        placeholder="Search by title"
                        value={choices.search}
                        onChange={(event) => choices.setSearch(event.target.value)}
                    />
                </div>

                <div className="grid max-h-[60vh] grid-cols-2 gap-3 overflow-y-auto sm:grid-cols-4">
                    {items.map((choice) => (
                        <button
                            key={choice.id}
                            type="button"
                            onClick={() => {
                                onPick(choice);
                                onOpenChange(false);
                            }}
                            className="group overflow-hidden rounded-md border text-left hover:ring-2 hover:ring-primary"
                        >
                            {tile(choice)}
                            <span className="block truncate px-2 py-1.5 text-xs">{choice.title}</span>
                        </button>
                    ))}
                    {!choices.loading && items.length === 0 && (
                        <p className="col-span-full py-8 text-center text-sm text-muted-foreground">{empty}</p>
                    )}
                    {choices.loading && items.length === 0 && (
                        <Loader2 className="col-span-full mx-auto my-8 size-5 animate-spin text-muted-foreground" />
                    )}
                </div>

                {choices.result && choices.result.last_page > 1 && (
                    <div className="flex items-center justify-between text-sm">
                        <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            disabled={choices.page <= 1}
                            onClick={() => choices.setPage(choices.page - 1)}
                        >
                            Previous
                        </Button>
                        <span className="text-muted-foreground">
                            Page {choices.result.current_page} of {choices.result.last_page}
                        </span>
                        <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            disabled={choices.page >= choices.result.last_page}
                            onClick={() => choices.setPage(choices.page + 1)}
                        >
                            Next
                        </Button>
                    </div>
                )}
            </DialogContent>
        </Dialog>
    );
}

export function ImagePicker(props: {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    onPick: (image: ImageChoice) => void;
}) {
    return (
        <Picker<ImageChoice>
            {...props}
            title="Choose an image"
            description="From the image library. Upload new ones there first."
            url="/app-splash/image-choices"
            empty="No images match."
            tile={(image) => <img src={image.url} alt="" className="aspect-video w-full bg-muted object-cover" />}
        />
    );
}

export function VideoPicker(props: {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    onPick: (video: VideoChoice) => void;
}) {
    return (
        <Picker<VideoChoice>
            {...props}
            title="Choose a video"
            description="From the video library. Add new ones there first."
            url="/app-splash/video-choices"
            empty="No videos match."
            tile={(video) =>
                video.thumbnail_url ? (
                    <img src={video.thumbnail_url} alt="" className="aspect-video w-full bg-muted object-cover" />
                ) : (
                    <span className="flex aspect-video w-full items-center justify-center bg-muted text-xs text-muted-foreground">
                        No preview
                    </span>
                )
            }
        />
    );
}
