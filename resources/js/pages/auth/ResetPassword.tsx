import { Form, Link } from '@inertiajs/react';

import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import AuthLayout from '@/layouts/auth-layout';

export default function ResetPassword({ email }: { email: string }) {
    return (
        <AuthLayout title="Reset your password" description="Enter the code from your email and choose a new password.">
            <Form
                action="/reset-password"
                method="post"
                resetOnError={['password', 'password_confirmation']}
                className="grid gap-5"
            >
                {({ errors, processing }) => (
                    <>
                        <Field label="Email" htmlFor="email" error={errors.email}>
                            <Input
                                id="email"
                                name="email"
                                type="email"
                                defaultValue={email}
                                autoComplete="email"
                                required
                            />
                        </Field>

                        <Field label="Code" htmlFor="code" error={errors.code}>
                            <Input
                                id="code"
                                name="code"
                                inputMode="numeric"
                                autoComplete="one-time-code"
                                maxLength={6}
                                autoFocus
                                required
                                className="tracking-[0.5em]"
                            />
                        </Field>

                        <Field label="New password" htmlFor="password" error={errors.password}>
                            <Input id="password" name="password" type="password" autoComplete="new-password" required />
                        </Field>

                        <Field
                            label="Confirm password"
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

                        <Button type="submit" disabled={processing} className="w-full">
                            Reset password
                        </Button>

                        <p className="text-center text-sm text-muted-foreground">
                            No code?{' '}
                            <Link href="/forgot-password" className="text-primary hover:underline">
                                Ask for another
                            </Link>
                        </p>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
