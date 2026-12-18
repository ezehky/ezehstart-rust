import { Form } from '@inertiajs/react';

import { Field } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import WorkspaceLayout, { useWorkspacePrefix } from '@/layouts/workspace-layout';

export default function Security() {
    const prefix = useWorkspacePrefix();

    return (
        <WorkspaceLayout title="Security">
            <PageHeader title="Security" description="Your password and where you're signed in." />

            <Card className="max-w-2xl">
                <CardHeader>
                    <CardTitle>Change password</CardTitle>
                    <CardDescription>Changing it signs you out everywhere else.</CardDescription>
                </CardHeader>
                <CardContent>
                    <Form
                        action={`${prefix}/security/password`}
                        method="put"
                        options={{ preserveScroll: true }}
                        resetOnSuccess
                        resetOnError
                        className="grid gap-5"
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field
                                    label="Current password"
                                    htmlFor="current_password"
                                    error={errors.current_password}
                                >
                                    <Input
                                        id="current_password"
                                        name="current_password"
                                        type="password"
                                        autoComplete="current-password"
                                        required
                                    />
                                </Field>

                                <Field label="New password" htmlFor="password" error={errors.password}>
                                    <Input
                                        id="password"
                                        name="password"
                                        type="password"
                                        autoComplete="new-password"
                                        required
                                    />
                                </Field>

                                <Field
                                    label="Confirm new password"
                                    htmlFor="password_confirmation"
                                    error={errors.password_confirmation}
                                >
                                    <Input
                                        id="password_confirmation"
                                        name="password_confirmation"
                                        type="password"
                                        autoComplete="new-password"
                                        required
                                    />
                                </Field>

                                <div>
                                    <Button type="submit" disabled={processing}>
                                        Update password
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>

            <Card className="max-w-2xl">
                <CardHeader>
                    <CardTitle>Other devices</CardTitle>
                    <CardDescription>
                        Sign out of every other browser and device, for instance after using a shared computer.
                    </CardDescription>
                </CardHeader>
                <CardContent>
                    <Form
                        action={`${prefix}/security/other-sessions`}
                        method="delete"
                        options={{ preserveScroll: true }}
                        resetOnSuccess
                        resetOnError
                        className="grid gap-5 sm:grid-cols-[1fr_auto] sm:items-end"
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field
                                    label="Confirm with your password"
                                    htmlFor="other_sessions_password"
                                    error={errors.password}
                                >
                                    <Input
                                        id="other_sessions_password"
                                        name="password"
                                        type="password"
                                        autoComplete="current-password"
                                        required
                                    />
                                </Field>
                                <Button type="submit" variant="outline" disabled={processing}>
                                    Sign out other devices
                                </Button>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
        </WorkspaceLayout>
    );
}
