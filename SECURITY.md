# Security Policy

## Reporting a Vulnerability

If you discover a security issue in WinDrift, please report it responsibly instead of opening a public issue:

- Use GitHub **Private Vulnerability Reporting** on [MinhMPT/WinDrift](https://github.com/MinhMPT/WinDrift/security/advisories/new).
- Include the WinDrift version, Windows build, steps to reproduce, and impact.

Please allow reasonable time for investigation and a fix before public disclosure.

## Build & Verification

- Official release binaries (`windrift.exe`) are built from this public repository using GitHub Actions on GitHub-hosted runners (`windows-latest`) triggered only by version tags (`v*`).
- Every release ships with a SHA-256 checksum (`SHA256SUMS.txt`) and a GitHub build provenance attestation (`actions/attest`) generated directly on the published binary.

## Privacy & Software Integrity

- WinDrift contains no telemetry, tracking, analytics, or account requirements.
- Optional network features are disabled or user-configured and documented in [README.md](README.md#privacy).
- Source code is licensed under GPL-3.0-only (library crates `motion`, `shapes`, and `compose` are MIT OR Apache-2.0).
