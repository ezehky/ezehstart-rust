import { Form, Link } from '@inertiajs/react';

import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import AuthLayout from '@/layouts/auth-layout';

export default function Login({ canRegister }: { canRegister: boolean }) {
    return (
        <AuthLayout title="Sign in" description="Enter your email and password to continue.">
            <Form action="/login" method="post" resetOnError={['password']} className="grid gap-5">
                {({ errors, processing }) => (
                    <>
                        <Field label="Email" htmlFor="email" error={errors.email}>
                            <Input id="email" name="email" type="email" autoComplete="email" autoFocus required />
                        </Field>

                        <Field
                            label={
                                <span className="flex w-full items-center justify-between">
                                    Password
                                    <Link
                                        href="/forgot-password"
                                        className="text-xs font-normal text-primary hover:underline"
                                    >
                                        Forgot password?
                                    </Link>
                                </span>
                            }
                            htmlFor="password"
                            error={errors.password}
                        >
                            <Input
                                id="password"
                                name="password"
                                type="password"
                                autoComplete="current-password"
                                required
                            />
                        </Field>

                        <Label htmlFor="remember" className="font-normal">
                            <Checkbox id="remember" name="remember" value="1" />
                            Remember me on this device
                        </Label>

                        <Button type="submit" disabled={processing} className="w-full">
                            Sign in
                        </Button>

                        {canRegister && (
                            <p className="text-center text-sm text-muted-foreground">
                                No account yet?{' '}
                                <Link href="/register" className="text-primary hover:underline">
                                    Create one
                                </Link>
                            </p>
                        )}
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
