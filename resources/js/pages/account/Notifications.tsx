import { useForm, usePage } from '@inertiajs/react';

import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import WorkspaceLayout from '@/layouts/workspace-layout';
import type { SharedProps } from '@/types';

interface NotificationType {
    id: number;
    title: string;
    description: string | null;
    enabled: boolean;
}

export default function Notifications({ types }: { types: NotificationType[] }) {
    const { impersonating } = usePage<SharedProps>().props;
    const form = useForm({ enabled: types.filter((type) => type.enabled).map((type) => type.id) });

    function toggle(id: number, on: boolean) {
        form.setData(
            'enabled',
            on ? [...form.data.enabled, id] : form.data.enabled.filter((enabled) => enabled !== id),
        );
    }

    function submit(event: React.FormEvent) {
        event.preventDefault();
        form.put('/app/notification-preferences', { preserveScroll: true });
    }

    return (
        <WorkspaceLayout title="Notifications">
            <PageHeader title="Notifications" description="Choose what shows up in your notification bell." />

            <Card className="max-w-2xl">
                <CardContent>
                    {types.length === 0 ? (
                        <p className="text-sm text-muted-foreground">There's nothing to choose from right now.</p>
                    ) : (
                        <form onSubmit={submit} className="grid gap-5">
                            <ul className="divide-y rounded-md border">
                                {types.map((type) => (
                                    <li key={type.id}>
                                        <label className="flex cursor-pointer items-start gap-3 px-4 py-3">
                                            <Checkbox
                                                className="mt-0.5"
                                                checked={form.data.enabled.includes(type.id)}
                                                onCheckedChange={(checked) => toggle(type.id, checked === true)}
                                            />
                                            <span className="grid gap-0.5">
                                                <span className="text-sm font-medium">{type.title}</span>
                                                {type.description && (
                                                    <span className="text-sm text-muted-foreground">
                                                        {type.description}
                                                    </span>
                                                )}
                                            </span>
                                        </label>
                                    </li>
                                ))}
                            </ul>
                            <div>
                                <Button type="submit" disabled={form.processing || impersonating !== null}>
                                    Save
                                </Button>
                                {impersonating && (
                                    <p className="mt-2 text-sm text-muted-foreground">
                                        Only the account holder can change these.
                                    </p>
                                )}
                            </div>
                        </form>
                    )}
                </CardContent>
            </Card>
        </WorkspaceLayout>
    );
}
