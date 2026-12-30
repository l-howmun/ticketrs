use app::models::User;
use laravel::auth::social::{self, Provider};
use laravel::auth::{MustVerifyEmail, TwoFactorCredentials, VerificationEmail};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn two_factor_settings_require_password_confirmation(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        password: "Strong!Password123",
    })
    .await?;

    app.get("/dashboard/account/two-factor")
        .acting_as(&user)
        .await
        .assert_redirect_to("/confirm-password");

    app.get("/confirm-password")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/ConfirmPassword");

    let confirm = app
        .post("/confirm-password")
        .acting_as(&user)
        .form([("password", "Strong!Password123")])
        .await;
    confirm.assert_redirect();

    app.get("/dashboard/account/two-factor")
        .acting_as(&user)
        .with_cookies_from(&confirm)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard/TwoFactor");

    Ok(())
}

#[laravel::test]
async fn organizers_can_enable_confirm_regenerate_and_disable_two_factor(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let setup = app
        .post("/dashboard/account/two-factor")
        .acting_as(&user)
        .password_confirmed()
        .await;
    setup.assert_redirect_to("/dashboard/account/two-factor");

    let setup_page = app
        .get("/dashboard/account/two-factor")
        .acting_as(&user)
        .with_cookies_from(&setup)
        .await
        .assert_ok()
        .assert_inertia();
    setup_page.component("Dashboard/TwoFactor");
    assert_eq!(setup_page.prop("enabled"), Some(&json!(false)));
    assert!(setup_page.prop("setup").and_then(|s| s["qrCode"].as_str()).is_some());
    assert!(setup_page.prop("setup").and_then(|s| s["key"].as_str()).is_some());

    app.post("/dashboard/account/two-factor/confirm")
        .acting_as(&user)
        .with_cookies_from(&setup)
        .form([("code", setup.two_factor_code())])
        .await
        .assert_redirect_to("/dashboard/account/two-factor")
        .assert_valid(&["code"]);

    let enabled_user = User::find_or_fail(user.id).await?;
    assert!(enabled_user.has_two_factor());
    let initial_codes = enabled_user
        .two_factor
        .as_ref()
        .expect("two_factor credentials should be set")
        .recovery_codes();
    assert_eq!(initial_codes.len(), 8);

    app.post("/dashboard/account/two-factor/recovery-codes")
        .acting_as(&enabled_user)
        .password_confirmed()
        .await
        .assert_redirect_to("/dashboard/account/two-factor");

    let regenerated_user = User::find_or_fail(user.id).await?;
    let next_codes = regenerated_user
        .two_factor
        .as_ref()
        .expect("two_factor credentials should remain set")
        .recovery_codes();
    assert_eq!(next_codes.len(), 8);
    assert_ne!(initial_codes, next_codes);

    app.delete("/dashboard/account/two-factor")
        .acting_as(&regenerated_user)
        .password_confirmed()
        .await
        .assert_redirect_to("/dashboard/account/two-factor");

    assert!(!User::find_or_fail(user.id).await?.has_two_factor());

    Ok(())
}

#[laravel::test]
async fn login_with_two_factor_accepts_totp_and_single_use_recovery_code(app: Application) -> laravel::Result<()> {
    let credentials = TwoFactorCredentials::generate()?;
    let recovery_code = credentials.recovery_codes()[0].clone();

    let user = create!(User::factory() {
        password: "Strong!Password123",
        two_factor: &credentials,
    })
    .await?;

    let login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "Strong!Password123")])
        .await;
    login.assert_redirect_to("/two-factor-challenge").assert_guest();

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", "000000")])
        .await
        .assert_invalid(&["code"])
        .assert_guest();

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", credentials.current_code().as_str())])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    let second_login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "Strong!Password123")])
        .await;
    second_login.assert_redirect_to("/two-factor-challenge").assert_guest();

    app.post("/two-factor-challenge")
        .with_cookies_from(&second_login)
        .form([("code", recovery_code.as_str())])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    let third_login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "Strong!Password123")])
        .await;
    app.post("/two-factor-challenge")
        .with_cookies_from(&third_login)
        .form([("code", recovery_code.as_str())])
        .await
        .assert_invalid(&["code"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn social_login_challenges_users_with_two_factor_enabled(app: Application) -> laravel::Result<()> {
    let credentials = TwoFactorCredentials::generate()?;
    let user = create!(User::factory() {
        email: "oauth2fa@example.my",
        provider: Some(Provider::GOOGLE),
        provider_id: Some("google-2fa-123"),
        two_factor: &credentials,
    })
    .await?;

    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-2fa-123")
            .name("OAuth Organizer")
            .verified_email("oauth2fa@example.my"),
    );

    let callback = app.get("/auth/google/callback").await;
    callback.assert_redirect_to("/two-factor-challenge").assert_guest();

    app.post("/two-factor-challenge")
        .with_cookies_from(&callback)
        .form([("code", credentials.current_code().as_str())])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn registration_and_resend_send_verification_email_and_verify_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let register = app
        .post("/register")
        .form([
            ("name", "Verify Me"),
            ("email", "verifyme@example.my"),
            ("password", "Strong!Password123"),
            ("password_confirmation", "Strong!Password123"),
        ])
        .await;
    register.assert_redirect_to("/dashboard");

    let user = User::query()
        .filter(User::email.eq("verifyme@example.my"))
        .first()
        .await?
        .expect("registered user should exist");
    assert!(!user.has_verified_email());

    let queued = mail.queued::<VerificationEmail>();
    assert_eq!(queued.len(), 1);
    let initial_url = queued[0].mailable().url.clone();

    let verify_page = app
        .get("/verify-email")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia();
    verify_page.component("Auth/VerifyEmail");
    assert_eq!(verify_page.prop("email"), Some(&json!("verifyme@example.my")));

    app.get(format!("{initial_url}&tampered=1"))
        .acting_as(&user)
        .await
        .assert_redirect_to("/verify-email")
        .assert_session_has(
            "status",
            "That verification link has expired or is invalid. Please request a new one.",
        );
    assert!(!User::find_or_fail(user.id).await?.has_verified_email());

    app.post("/verify-email")
        .acting_as(&user)
        .await
        .assert_redirect_to("/verify-email")
        .assert_session_has("status", "We've sent you a new verification link.");

    let updated_queued = mail.queued::<VerificationEmail>();
    assert_eq!(updated_queued.len(), 2);
    let resend_url = updated_queued[1].mailable().url.clone();

    app.get(&resend_url)
        .acting_as(&user)
        .await
        .assert_redirect_to("/dashboard");

    assert!(User::find_or_fail(user.id).await?.has_verified_email());

    Ok(())
}

#[laravel::test]
async fn changing_email_clears_verification_and_sends_new_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory() {
        email: "old-email@example.my",
        password: "Strong!Password123",
    })
    .await?;
    assert!(user.has_verified_email());

    app.put("/dashboard/account/profile")
        .acting_as(&user)
        .form([
            ("name", user.name.as_str()),
            ("email", "new-email@example.my"),
            ("current_password", "Strong!Password123"),
        ])
        .await
        .assert_redirect_to("/dashboard/account");

    let updated = User::find_or_fail(user.id).await?;
    assert_eq!(updated.email, "new-email@example.my");
    assert!(!updated.has_verified_email());

    let queued = mail.queued::<VerificationEmail>();
    assert_eq!(queued.len(), 1);
    let link = queued[0].mailable().url.clone();

    app.get(&link)
        .acting_as(&updated)
        .await
        .assert_redirect_to("/dashboard");
    assert!(User::find_or_fail(user.id).await?.has_verified_email());

    Ok(())
}
