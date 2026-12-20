import { Form, Link, router, usePage } from '@inertiajs/react';
import { Fingerprint } from 'lucide-react';
import { useEffect, useState } from 'react';

import { Field, InputError } from '@/components/field';
import { type SocialProvider, SocialSignIn } from '@/components/social-sign-in';
import { Turnstile } from '@/components/turnstile';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import AuthLayout from '@/layouts/auth-layout';
import { browserSupportsWebAuthn, explainPasskeyError, signInCredential } from '@/lib/passkeys';

export default function Login({
    canRegister,
    passkeys,
    captchaRequired,
    socialProviders,
    codeSignIn,
}: {
    canRegister: boolean;
    passkeys: boolean;
    captchaRequired: boolean;
    socialProviders: SocialProvider[];
    codeSignIn: boolean;
}) {
    return (
        <AuthLayout title="Sign in" description="Enter your email and password to continue.">
            <SocialSignIn providers={socialProviders} />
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

                        {captchaRequired && <Turnstile action="login" errors={errors} />}

                        <Button type="submit" disabled={processing} className="w-full">
                            Sign in
                        </Button>

                        {codeSignIn && (
                            <Link href="/login/code" className="text-center text-sm text-primary hover:underline">
                                Email me a sign-in code instead
                            </Link>
                        )}

                        {passkeys && <PasskeySignIn />}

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

/** Hidden where the browser can't do WebAuthn, so nobody sees a button that can only fail. */
function PasskeySignIn() {
    const serverError = usePage().props.errors?.passkey as string | undefined;
    const [supported, setSupported] = useState(false);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);

    useEffect(() => setSupported(browserSupportsWebAuthn()), []);

    if (!supported) {
        return null;
    }

    const signIn = async (form: HTMLFormElement | null) => {
        const remember = form ? new FormData(form).has('remember') : false;
        setBusy(true);
        setError(null);
        try {
            const credential = await signInCredential('/passkey-challenges');
            router.post('/passkey-session', { credential, remember }, { onFinish: () => setBusy(false) });
        } catch (failure) {
            setError(explainPasskeyError(failure));
            setBusy(false);
        }
    };

    return (
        <div className="grid gap-2">
            <div className="flex items-center gap-3 text-xs text-muted-foreground">
                <span className="h-px flex-1 bg-border" />
                or
                <span className="h-px flex-1 bg-border" />
            </div>
            <Button
                type="button"
                variant="outline"
                className="w-full"
                disabled={busy}
                onClick={(event) => signIn(event.currentTarget.form)}
            >
                <Fingerprint /> Sign in with a passkey
            </Button>
            <InputError message={error ?? serverError} />
        </div>
    );
}
