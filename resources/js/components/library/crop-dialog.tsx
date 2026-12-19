import { router } from '@inertiajs/react';
import { useRef, useState, type PointerEvent } from 'react';

import { InputError } from '@/components/field';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import type { LibraryImage } from '@/types';

/** A box as fractions of the picture, 0 to 1, which is what the server takes. */
interface Box {
    x: number;
    y: number;
    width: number;
    height: number;
}

const presets: { label: string; ratio: number | null }[] = [
    { label: 'Free', ratio: null },
    { label: 'Square', ratio: 1 },
    { label: '16:9', ratio: 16 / 9 },
    { label: '4:3', ratio: 4 / 3 },
];

const clamp = (value: number) => Math.min(1, Math.max(0, value));

/** The largest box of this shape that fits, centred. Ratios are in pixels, so the picture's own shape counts. */
function centred(ratio: number | null, image: LibraryImage): Box {
    if (!ratio || !image.width || !image.height) {
        return { x: 0.1, y: 0.1, width: 0.8, height: 0.8 };
    }

    const pictureRatio = image.width / image.height;
    const width = ratio > pictureRatio ? 1 : ratio / pictureRatio;
    const height = ratio > pictureRatio ? pictureRatio / ratio : 1;

    return { x: (1 - width) / 2, y: (1 - height) / 2, width, height };
}

export function CropDialog({ image, base, onClose }: { image: LibraryImage; base: string; onClose: () => void }) {
    const frame = useRef<HTMLDivElement>(null);
    const drag = useRef<{ mode: 'draw' | 'move'; startX: number; startY: number; origin: Box } | null>(null);
    const [box, setBox] = useState<Box>(() => centred(null, image));
    const [error, setError] = useState<string>();
    const [processing, setProcessing] = useState(false);

    function point(event: PointerEvent) {
        const rect = frame.current!.getBoundingClientRect();

        return {
            x: clamp((event.clientX - rect.left) / rect.width),
            y: clamp((event.clientY - rect.top) / rect.height),
        };
    }

    function start(event: PointerEvent<HTMLDivElement>) {
        const { x, y } = point(event);
        const inside = x >= box.x && x <= box.x + box.width && y >= box.y && y <= box.y + box.height;

        event.currentTarget.setPointerCapture(event.pointerId);
        drag.current = { mode: inside ? 'move' : 'draw', startX: x, startY: y, origin: box };
    }

    function update(event: PointerEvent<HTMLDivElement>) {
        const current = drag.current;

        if (!current) {
            return;
        }

        const { x, y } = point(event);

        if (current.mode === 'move') {
            const { origin } = current;

            setBox({
                ...origin,
                x: Math.min(1 - origin.width, Math.max(0, origin.x + x - current.startX)),
                y: Math.min(1 - origin.height, Math.max(0, origin.y + y - current.startY)),
            });

            return;
        }

        setBox({
            x: Math.min(current.startX, x),
            y: Math.min(current.startY, y),
            width: Math.abs(x - current.startX),
            height: Math.abs(y - current.startY),
        });
    }

    function save() {
        router.put(
            `${base}/images/${image.id}/crop`,
            { ...box },
            {
                preserveScroll: true,
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
                onError: (errors) => setError(errors.width ?? Object.values(errors)[0]),
                onSuccess: onClose,
            },
        );
    }

    const pixels =
        image.width && image.height
            ? `${Math.round(box.width * image.width)} × ${Math.round(box.height * image.height)} px`
            : null;

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent className="sm:max-w-3xl">
                <DialogHeader>
                    <DialogTitle>Crop “{image.title}”</DialogTitle>
                    <DialogDescription>
                        Drag across the picture to draw the area to keep, or drag the box to move it. The file is cut in
                        place, so every page already using it shows the cropped version.
                    </DialogDescription>
                </DialogHeader>

                <div className="flex flex-wrap gap-2">
                    {presets.map((preset) => (
                        <Button
                            key={preset.label}
                            type="button"
                            size="sm"
                            variant="outline"
                            onClick={() => setBox(centred(preset.ratio, image))}
                        >
                            {preset.label}
                        </Button>
                    ))}
                </div>

                <div className="flex justify-center rounded-md bg-muted p-2">
                    <div
                        ref={frame}
                        className="relative w-fit cursor-crosshair touch-none overflow-hidden select-none"
                        onPointerDown={start}
                        onPointerMove={update}
                        onPointerUp={() => (drag.current = null)}
                    >
                        <img
                            src={image.preview_url}
                            alt={image.alt_text ?? image.title}
                            draggable={false}
                            className="block max-h-[60vh] max-w-full"
                        />
                        <div
                            className="absolute cursor-move border-2 border-white shadow-[0_0_0_9999px_rgba(0,0,0,0.55)]"
                            style={{
                                left: `${box.x * 100}%`,
                                top: `${box.y * 100}%`,
                                width: `${box.width * 100}%`,
                                height: `${box.height * 100}%`,
                            }}
                        />
                    </div>
                </div>

                {pixels && <p className="text-center text-xs text-muted-foreground">{pixels}</p>}
                <InputError message={error} />

                <DialogFooter>
                    <Button type="button" variant="outline" onClick={onClose}>
                        Cancel
                    </Button>
                    <Button type="button" disabled={processing || box.width <= 0 || box.height <= 0} onClick={save}>
                        Crop image
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
}
