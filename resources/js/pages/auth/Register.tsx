import { Form, Link, router } from '@inertiajs/react';
import { Fingerprint } from 'lucide-react';
import { useEffect, useState } from 'react';

import { Field, InputError } from '@/components/field';
import { Turnstile } from '@/components/turnstile';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { ConsentLabel } from '@/components/consent-label';
import { type SocialProvider, SocialSignIn } from '@/components/social-sign-in';
import AuthLayout from '@/layouts/auth-layout';
import { browserSupportsWebAuthn, ChallengeRefused, explainPasskeyError, registrationCredential } from '@/lib/passkeys';

export default function Register({
    policies,
    socialProviders,
    codeSignIn,
    passkeys,
}: {
    policies: { title: string; href: string }[];
    socialProviders: SocialProvider[];
    codeSignIn: boolean;
    passkeys: boolean;
}) {
    return (
        <AuthLayout title="Create an account" description="It takes less than a minute.">
            <SocialSignIn providers={socialProviders} />
            <Form
                action="/register"
                method="post"
                resetOnError={['password', 'password_confirmation']}
                className="grid gap-5"
            >
                {({ errors, processing }) => (
                    <>
                        <Field label="Name" htmlFor="name" error={errors.name}>
                            <Input id="name" name="name" autoComplete="name" autoFocus required />
                        </Field>

                        <Field label="Email" htmlFor="email" error={errors.email}>
                            <Input id="email" name="email" type="email" autoComplete="email" required />
                        </Field>

                        <Field
                            label="Password"
                            htmlFor="password"
                            error={errors.password}
                            hint="At least 8 characters, with letters and numbers."
                        >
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

                        <div className="grid gap-1.5">
                            <Label className="items-start font-normal leading-snug">
                                <Checkbox name="agreed_to_terms" value="1" className="mt-0.5" />
                                <span>
                                    <ConsentLabel policies={policies} />
                                </span>
                            </Label>
                            {errors.agreed_to_terms && (
                                <p className="text-sm text-destructive">{errors.agreed_to_terms}</p>
                            )}
                        </div>

                        <Turnstile action="register" errors={errors} />

                        <Button type="submit" disabled={processing} className="w-full">
                            Create account
                        </Button>

                        {passkeys && <PasskeySignUp />}

                        {codeSignIn && (
                            <Link href="/login/code" className="text-center text-sm text-primary hover:underline">
                                Rather not have a password? Sign up with an email code
                            </Link>
                        )}

                        <p className="text-center text-sm text-muted-foreground">
                            Already registered?{' '}
                            <Link href="/login" className="text-primary hover:underline">
                                Sign in
                            </Link>
                        </p>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}

/**
 * Swaps the password for a key made on this device: the rest of the form (name, address,
 * consent, captcha) is read from the same fields. The password fields are left empty.
 */
function PasskeySignUp() {
    const [supported, setSupported] = useState(false);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);

    useEffect(() => setSupported(browserSupportsWebAuthn()), []);

    if (!supported) {
        return null;
    }

    const signUp = async (form: HTMLFormElement | null) => {
        if (!form) {
            return;
        }
        const data = new FormData(form);
        const text = (field: string) => {
            const value = data.get(field);
            return typeof value === 'string' ? value : '';
        };
        const details = {
            name: text('name'),
            email: text('email'),
            agreed_to_terms: data.has('agreed_to_terms'),
            captcha: text('captcha'),
        };

        setBusy(true);
        setError(null);
        try {
            const credential = await registrationCredential('/register/passkey-challenges', details);
            router.post('/register/passkey', { ...details, credential }, { onFinish: () => setBusy(false) });
        } catch (failure) {
            setError(
                failure instanceof ChallengeRefused
                    ? (Object.values(failure.errors)[0] ?? 'Please check your details.')
                    : explainPasskeyError(failure),
            );
            setBusy(false);
        }
    };

    return (
        <div className="grid gap-2">
            <Button
                type="button"
                variant="outline"
                className="w-full"
                disabled={busy}
                onClick={(event) => signUp(event.currentTarget.form)}
            >
                <Fingerprint /> Create it with a passkey instead
            </Button>
            <p className="text-center text-xs text-muted-foreground">
                No password: your fingerprint, face or device PIN signs you in.
            </p>
            <InputError message={error ?? undefined} />
        </div>
    );
}
