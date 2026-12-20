import { Form } from '@inertiajs/react';

import { InputError } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Textarea } from '@/components/ui/textarea';
import WorkspaceLayout from '@/layouts/workspace-layout';

export default function RawConfig({ config }: { config: string }) {
    return (
        <WorkspaceLayout title="Raw configuration">
            <PageHeader
                title="Raw configuration"
                description="Every site setting as JSON. It is read back into the same settings the other screens save, so a wrong type is refused and a key left out takes its default. API keys are never here: they live in .env."
            />

            <Card>
                <CardContent>
                    <Form action="/app-splash/settings/raw" method="put" className="grid gap-4">
                        {({ errors, processing }) => (
                            <>
                                <Textarea
                                    name="config"
                                    defaultValue={config}
                                    rows={30}
                                    spellCheck={false}
                                    aria-label="Configuration"
                                    className="font-mono text-xs"
                                />
                                <InputError message={errors.config} />
                                <Button type="submit" disabled={processing} className="justify-self-start">
                                    Save configuration
                                </Button>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
        </WorkspaceLayout>
    );
}
