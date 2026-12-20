/**
 * The browser half of a passkey ceremony. The server hands over a challenge, the device signs
 * it after a fingerprint, face or PIN, and the signed answer goes back. Nothing secret travels
 * either way: the private key never leaves the device.
 */
import { browserSupportsWebAuthn, startAuthentication, startRegistration } from '@simplewebauthn/browser';

export { browserSupportsWebAuthn };

/** `fetch` doesn't read the XSRF-TOKEN cookie the way Inertia does, so pass it on by hand. */
async function challenge(url: string) {
    const token = document.cookie
        .split('; ')
        .find((cookie) => cookie.startsWith('XSRF-TOKEN='))
        ?.slice('XSRF-TOKEN='.length);

    const response = await fetch(url, {
        method: 'POST',
        credentials: 'same-origin',
        headers: {
            Accept: 'application/json',
            ...(token ? { 'X-XSRF-TOKEN': decodeURIComponent(token) } : {}),
        },
    });
    if (!response.ok) {
        throw new Error('challenge');
    }

    return response.json();
}

/** A signed sign-in answer, as JSON for the form. */
export async function signInCredential(challengeUrl: string) {
    const optionsJSON = await challenge(challengeUrl);

    return JSON.stringify(await startAuthentication({ optionsJSON }));
}

/** A new key's registration answer, as JSON for the form. */
export async function registrationCredential(challengeUrl: string) {
    const optionsJSON = await challenge(challengeUrl);

    return JSON.stringify(await startRegistration({ optionsJSON }));
}

/** What went wrong, in words somebody can act on. A closed prompt is by far the most common. */
export function explainPasskeyError(error: unknown) {
    switch (error instanceof Error ? error.name : '') {
        case 'NotAllowedError':
        case 'AbortError':
            return 'The passkey prompt was closed before it finished.';
        case 'InvalidStateError':
            return 'This device already holds a passkey for your account.';
        case 'SecurityError':
            return 'Passkeys need a secure (https) connection to this site.';
        default:
            return 'Your device could not complete the passkey request.';
    }
}
