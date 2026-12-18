import { Head, Link } from '@inertiajs/react';

import { Button } from '@/components/ui/button';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <div className="flex min-h-svh flex-col items-center justify-center gap-6 bg-background px-6 text-center">
            <Head title={`${error.status}`} />
            <p className="text-6xl font-semibold tracking-tight text-primary tabular-nums">{error.status}</p>
            <p className="max-w-md text-muted-foreground">{error.message}</p>
            <Button variant="outline" asChild>
                <Link href="/">Go home</Link>
            </Button>
        </div>
    );
}
