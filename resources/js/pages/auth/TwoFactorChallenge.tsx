import { Form } from '@inertiajs/react';
import { useState } from 'react';

import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import AuthLayout from '@/layouts/auth-layout';

export default function TwoFactorChallenge() {
    const [recovery, setRecovery] = useState(false);

    return (
        <AuthLayout
            title="Two-factor authentication"
            description={
                recovery
                    ? 'Enter one of the recovery codes you saved when you turned two-factor on.'
                    : 'Enter the six-digit code from your authenticator app.'
            }
        >
            <div className="grid gap-5">
                <Form
                    key={recovery ? 'recovery' : 'code'}
                    action="/two-factor-challenge"
                    method="post"
                    resetOnError
                    className="grid gap-5"
                >
                    {({ errors, processing }) => (
                        <>
                            {recovery ? (
                                <Field label="Recovery code" htmlFor="recovery_code" error={errors.recovery_code}>
                                    <Input
                                        id="recovery_code"
                                        name="recovery_code"
                                        autoComplete="off"
                                        autoFocus
                                        required
                                    />
                                </Field>
                            ) : (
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
                            )}

                            <Button type="submit" disabled={processing} className="w-full">
                                Continue
                            </Button>
                        </>
                    )}
                </Form>

                <Button variant="link" className="px-0 text-sm" onClick={() => setRecovery(!recovery)}>
                    {recovery ? 'Use your authenticator app instead' : 'Use a recovery code instead'}
                </Button>
            </div>
        </AuthLayout>
    );
}
