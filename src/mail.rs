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

#[derive(Mailable)]
#[mail(subject = "Your account is scheduled for deletion")]
pub struct AccountDeletionScheduled {
    pub app_name: String,
    pub name: String,
    pub date: String,
    pub cancel_url: String,
}

#[derive(Mailable)]
#[mail(subject = "Your account will be deleted {lead}")]
pub struct AccountDeletionReminder {
    pub app_name: String,
    pub name: String,
    pub lead: String,
    pub date: String,
    pub cancel_url: String,
}

#[derive(Mailable)]
#[mail(subject = "Your account is no longer scheduled for deletion")]
pub struct AccountDeletionCancelled {
    pub app_name: String,
    pub name: String,
}

#[derive(Mailable)]
#[mail(subject = "Please verify your email address")]
pub struct UnverifiedAccountWarning {
    pub app_name: String,
    pub name: String,
    pub days: i64,
    pub url: String,
}

#[derive(Mailable)]
#[mail(subject = "We missed you at {app_name}")]
pub struct InactivityReminder {
    pub app_name: String,
    pub name: String,
    pub days_away: i64,
    pub url: String,
}

/// A service notice, not marketing: it links to the version now in force.
#[derive(Mailable)]
#[mail(subject = "We have updated our {title}")]
pub struct PolicyUpdated {
    pub app_name: String,
    pub name: String,
    pub title: String,
    pub intro: Option<String>,
    pub date: String,
    pub url: String,
}
