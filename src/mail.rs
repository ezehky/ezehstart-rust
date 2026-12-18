use laravel::mail::Mailable;

/// Sent on registration, carrying the first verification code when verification is on.
#[derive(Mailable)]
#[mail(subject = "Welcome to {app_name}")]
pub struct Welcome {
    pub app_name: String,
    pub name: String,
    pub code: Option<String>,
    pub minutes: i64,
}

#[derive(Mailable)]
#[mail(subject = "Your verification code")]
pub struct VerificationCode {
    pub name: String,
    pub code: String,
    pub minutes: i64,
}

#[derive(Mailable)]
#[mail(subject = "Your password reset code")]
pub struct PasswordResetCode {
    pub name: String,
    pub code: String,
    pub minutes: i64,
}
