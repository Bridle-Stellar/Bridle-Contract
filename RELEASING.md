# Releasing

Releases are built by `.github/workflows/release.yml` when a version tag is
pushed. The workflow publishes a GitHub Release with the wasm, its SHA-256
and a CycloneDX SBOM.

## Steps

1. On a branch, bump `version` in `Cargo.toml` and update `Cargo.lock`.
2. In `CHANGELOG.md`, move the notes from `## [Unreleased]` under a new
   heading for the version, in this exact form:

   ```markdown
   ## [0.3.0] - 2026-12-20
   ```

   Leave an empty `## [Unreleased]` section above it.
3. Merge that to `main`.
4. Tag the merge commit and push the tag:

   ```bash
   git tag v0.3.0
   git push origin v0.3.0
   ```

## SBOM

The workflow generates a software bill of materials with
[cargo-cyclonedx](https://github.com/CycloneDX/cyclonedx-rust-cargo) and
attaches it to the release as `bridle_contract.cdx.json`, next to the wasm
and `bridle_contract.wasm.sha256`. It is CycloneDX 1.5 JSON, listing the
crates and versions that go into the build, so anyone can audit the
dependencies of a released wasm (for example with `grype sbom:` or
`osv-scanner --sbom`).

Before publishing, the workflow checks that the file is CycloneDX 1.5 and
lists at least one component; a malformed or empty SBOM fails the release.
To produce one locally:

```bash
cargo install cargo-cyclonedx --locked
cargo cyclonedx --format json --spec-version 1.5 --override-filename bridle_contract.cdx
```

## What the workflow checks

The release fails before building anything unless:

- the tag matches the version in `Cargo.toml` (tag `v0.3.0` needs
  `version = "0.3.0"`), and
- `CHANGELOG.md` contains a `## [0.3.0]` heading for that version.

A missing changelog entry stops the release with:

```text
CHANGELOG.md has no '## [0.3.0]' section for tag v0.3.0. Move the
[Unreleased] notes under a '## [0.3.0] - YYYY-MM-DD' heading, merge that to
main, and push the tag again (see RELEASING.md).
```

To fix it, merge the changelog heading to `main`, delete the tag locally and
on the remote (`git tag -d v0.3.0 && git push origin :refs/tags/v0.3.0`),
and tag the new commit again.

The release notes include the matching CHANGELOG section, so write it for
people who will read it on the release page.
