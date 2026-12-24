# Security Policy

## Supported Versions

| Version | Supported          |
| ------- | ------------------ |
| 0.2.x   | :white_check_mark: |
| < 0.2.0 | :x:                |

**Note:** This project follows semantic versioning. Only the latest 0.x minor series receives security updates.

## Reporting a Vulnerability

**Do not use GitHub issues for security vulnerabilities.**

Instead, please report security issues via private email:

📧 **security@bridle-contract.internal**

For encrypted communication, our PGP key is available upon request.

### What to Include

When reporting a vulnerability, please include:

1. **Description** of the vulnerability
2. **Steps to reproduce** - exact commands or code that trigger the issue
3. **Impact** - how an attacker could exploit this
4. **Environment** - Rust version, crate version, OS
5. **Your contact information** - so we can follow up

### Response Timeline

We aim to acknowledge your report within:

| Severity | Acknowledgment | Remediation Estimate |
| -------- | -------------- | -------------------- |
| Critical | 24 hours       | 7 days               |
| High     | 48 hours       | 14 days              |
| Medium   | 5 business days | 30 days             |
| Low      | 10 business days | 60 days            |

*Severity is determined by our assessment of potential impact to users.*

### Public Disclosure

We follow a 90-day disclosure timeline:
- Day 0: Vulnerability reported
- Day 90: Public disclosure (unless extended by mutual agreement)
- We will notify you 14 days before public disclosure

## Security Best Practices

### For Users

1. **Keep dependencies updated** - Run `cargo update` regularly
2. **Use the latest version** - Check `CHANGELOG.md` for version history
3. **Review audit reports** - See `docs/AUDIT_READINESS.md`
4. **Enable Rust security features** - Use `RUSTSEC` audit in CI

### For Contributors

1. **Run `cargo clippy`** before committing
2. **Review the security questions** in `docs/AUDIT_READINESS.md`
3. **Use `cargo test`** - All tests must pass
4. **Code review** - Security-sensitive changes require 2 approvals

## Security Features

This contract includes:

- **Explicit RejectReason ordering** - Prevents ambiguity in error handling
- **Preview/Spend parity** - Ensures simulation matches execution
- **Rate limiting checks** - Prevents resource exhaustion
- **Authorization validation** - Enforces access control

## Known Limitations

1. **No formal verification** - Code is unit-tested but not formally verified
2. **No fuzzing** - Fuzz testing is not currently integrated
3. **Manual audits required** - Security reviews should be scheduled before major releases

## Acknowledgments

We thank the following security researchers and teams:

- [Rust Security Advisory Board](https://github.com/rustsec/advisory-db)
- [OSSF Scorecard](https://github.com/ossf/scorecard)

---

*Last updated: 2026-12-20*
