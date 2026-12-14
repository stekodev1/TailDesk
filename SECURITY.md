# Security Policy

## Supported Versions

| Version | Supported |
| ------- | --------- |
| 0.2.x   | Yes       |
| < 0.2.0 | No        |

## Security Architecture

TailDesk is designed from the ground up for **zero-trust private networks**:

- **End-to-End Encryption**: Every session runs over QUIC with mandatory **TLS 1.3** and persistent **Ed25519** device identities.
- **Zero Public Exposure by Default**: Incoming connections are restricted to Tailscale (`100.64.0.0/10`, `fd7a:115c:a1e0::/48`) and private LAN ranges (`10/8`, `172.16/12`, `192.168/16`, `fe80::/10`, `fc00::/7`). Public internet IPs are dropped automatically before authentication.
- **Unattended Access Protection**: Passwords are stored locally as **Argon2id** hashes (never plaintext) and verified over the encrypted QUIC channel with **exponential-backoff rate limiting** (brute-force protection).
- **Zero Telemetry & Zero Third-Party Relays**: TailDesk never phones home, never collects analytics, and never routes your screen through external servers.

## Reporting a Vulnerability

If you discover a security vulnerability in TailDesk, please **do not** open a public GitHub issue.

Instead, report it privately via **GitHub Security Advisories** ("Security" tab -> "Report a vulnerability").
We aim to acknowledge reports within 48 hours and release a fix as quickly as possible.
