/** Every policy is one click away from its checkbox: agreeing to terms you can't reach isn't consent. */
export function ConsentLabel({ policies }: { policies: { title: string; href: string }[] }) {
    if (policies.length === 0) {
        return <>I agree to the terms of service and privacy policy.</>;
    }

    return (
        <>
            I agree to the{' '}
            {policies.map((policy, index) => (
                <span key={policy.href}>
                    <a
                        href={policy.href}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="text-primary hover:underline"
                    >
                        {policy.title}
                    </a>
                    {index < policies.length - 2 ? ', ' : index === policies.length - 2 ? ' and ' : ''}
                </span>
            ))}
            .
        </>
    );
}
