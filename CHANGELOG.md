# Changelog

All notable changes to this contract are documented here. The format is
based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the
project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
While the version is 0.x, a minor version bump can change the on-chain
interface; `supported_interface()` reports the revision; see
[docs/VERSIONING.md](docs/VERSIONING.md).

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-20

### Added
- Security policy documentation in SECURITY.md
- Preview/spend parity testing infrastructure
- Deterministic property-based tests (1000+ cases)
- 10 security audit questions in docs/AUDIT_READINESS.md

### Changed
- Updated project version to 0.2.0
- `check_parity()` visibility changed to internal (for tests)

### Testing
- 17 unit tests (all passing)
- 1 doc test (all passing)
- Property-based tests with fixed seed for reproducibility

---

## [0.1.0] - Initial release

### Added
- RejectReason enum with 8 variants
- Explicit precedence ordering for multi-failure scenarios
- Request/Response model with validation
- Policy and spend operations
- 11 rule ordering tests
