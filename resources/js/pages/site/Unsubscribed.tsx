import { Link } from '@inertiajs/react';
import { MailX } from 'lucide-react';

import { Button } from '@/components/ui/button';
import SiteLayout from '@/layouts/site-layout';

export default function Unsubscribed({ email }: { email: string }) {
    return (
        <SiteLayout>
            <div className="mx-auto grid w-full max-w-lg justify-items-center gap-4 px-4 py-20 text-center">
                <span className="flex size-12 items-center justify-center rounded-full bg-muted">
                    <MailX className="size-6 text-muted-foreground" />
                </span>
                <h1 className="text-2xl font-semibold tracking-tight">You're unsubscribed</h1>
                <p className="text-muted-foreground">
                    {email} won't get the newsletter any more. Changed your mind? Sign up again from the footer at any
                    time.
                </p>
                <Button asChild variant="outline">
                    <Link href="/">Back to the site</Link>
                </Button>
            </div>
        </SiteLayout>
    );
}
