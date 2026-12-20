import { Form, Link } from '@inertiajs/react';

import { Field } from '@/components/field';
import { Turnstile } from '@/components/turnstile';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import AuthLayout from '@/layouts/auth-layout';

export default function ForgotPassword() {
    return (
        <AuthLayout title="Forgot your password?" description="We'll email you a six-digit code to reset it.">
            <Form action="/forgot-password" method="post" className="grid gap-5">
                {({ errors, processing }) => (
                    <>
                        <Field label="Email" htmlFor="email" error={errors.email}>
                            <Input id="email" name="email" type="email" autoComplete="email" autoFocus required />
                        </Field>

                        <Turnstile action="password-reset" errors={errors} />

                        <Button type="submit" disabled={processing} className="w-full">
                            Send reset code
                        </Button>

                        <p className="text-center text-sm text-muted-foreground">
                            Remembered it?{' '}
                            <Link href="/login" className="text-primary hover:underline">
                                Back to sign in
                            </Link>
                        </p>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
