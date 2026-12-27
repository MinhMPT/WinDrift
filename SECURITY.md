# Security Policy

## Reporting a Vulnerability

If you discover a security issue in WinDrift, please report it responsibly instead of opening a public issue:

- Use GitHub **Private Vulnerability Reporting** on [MinhMPT/WinDrift](https://github.com/MinhMPT/WinDrift/security/advisories/new).
- Include the WinDrift version, Windows build, steps to reproduce, and impact.

Please allow reasonable time for investigation and a fix before public disclosure.

## Code Signing Policy

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

### Build & Signing Process

- Official release binaries (`windrift.exe`) are built from this public repository using GitHub Actions on GitHub-hosted runners (`windows-latest`) triggered only by version tags (`v*`).
- When SignPath signing is configured, unsigned build artifacts are submitted directly from the GitHub Actions workflow to SignPath with `wait-for-completion: true`.
- Checksums (`SHA256SUMS.txt`) and GitHub build provenance attestations (`actions/attest`) are generated on the final signed binary.

### Team Roles

- **Committers and Reviewers:** [@MinhMPT](https://github.com/MinhMPT)
- **Approvers:** [@MinhMPT](https://github.com/MinhMPT)

### Privacy & Software Integrity

- WinDrift contains no telemetry, tracking, analytics, or account requirements.
- Optional network features are disabled or user-configured and documented in [README.md](README.md#privacy).
- Source code is licensed under GPL-3.0-only (library crates `motion`, `shapes`, and `compose` are MIT OR Apache-2.0).
