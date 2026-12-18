## Summary

<!-- Describe what this PR changes and why. -->

## Security Checklist

Complete for any PR touching routes, handlers, auth, payments, models, or config:

- [ ] **Authorization & Policies:** Every protected route enforces `Authenticate` and/or a resource `#[policy]` check (no IDOR / cross-organizer access).
- [ ] **Signed URLs / Tokens:** Guest-accessible order or scanner endpoints validate cryptographic signatures (`ValidateSignature` / `has_valid_signature`).
- [ ] **Rate Limiting:** Public mutation, auth, reservation, and webhook routes have `Throttle` or `rate_limit` protection.
- [ ] **Fail-Closed Secrets & Defaults:** Missing secrets reject requests (`401`/`403`) rather than falling back to unauthenticated access; demo/sandbox features default to `false` and are blocked when `APP_ENV=production`.
- [ ] **Least-Privilege Data Exposure:** Public APIs serialize explicit DTO structs (not raw models) and sensitive model columns have `#[serde(skip)]`.
- [ ] **Output & Export Safety:** Untrusted inputs are validated with `Valid<T>` and CSV/HTML outputs neutralize injection (`=`, `+`, `-`, `@`).
- [ ] **Regression Tests:** Security-sensitive behavior is covered in `tests/security.rs`.

## Verification

- [ ] `cargo fmt --check`
- [ ] `cargo clippy --all-targets -- -D warnings`
- [ ] `cargo test`
- [ ] `npm run types:check && npm run check`
