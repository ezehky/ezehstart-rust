import { Form, router } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import AuthLayout from '@/layouts/auth-layout';

export default function VerifyEmail({ email, resendIn }: { email: string; resendIn: number }) {
    const [wait, setWait] = useState(resendIn);

    useEffect(() => setWait(resendIn), [resendIn]);

    useEffect(() => {
        if (wait <= 0) {
            return;
        }

        const timer = window.setTimeout(() => setWait(wait - 1), 1000);

        return () => window.clearTimeout(timer);
    }, [wait]);

    return (
        <AuthLayout
            title="Verify your email"
            description={
                <>
                    We sent a six-digit code to <strong>{email}</strong>.
                </>
            }
        >
            <div className="grid gap-5">
                <Form action="/email/verify" method="post" resetOnError className="grid gap-5">
                    {({ errors, processing }) => (
                        <>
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

                            <Button type="submit" disabled={processing} className="w-full">
                                Verify
                            </Button>
                        </>
                    )}
                </Form>

                <div className="flex items-center justify-between text-sm">
                    <Form action="/email/verification-code" method="post">
                        {({ processing }) => (
                            <Button type="submit" variant="link" className="px-0" disabled={processing || wait > 0}>
                                {wait > 0 ? `Send another code in ${wait}s` : 'Send another code'}
                            </Button>
                        )}
                    </Form>

                    <Button
                        variant="link"
                        className="px-0 text-muted-foreground"
                        onClick={() => router.post('/logout')}
                    >
                        Sign out
                    </Button>
                </div>
            </div>
        </AuthLayout>
    );
}
