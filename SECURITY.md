# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability in Plinth, please do **not** open a public issue. Report it privately using GitHub Security Advisories on [`yash-aeron/plinth`](https://github.com/yash-aeron/plinth/security/advisories/new).

Please include:

- Affected crate, file, or component
- Reproduction steps or proof of concept
- Impact assessment and any suggested remediation

## Security Architecture Notes

- **LAN Sync Authentication:** Pairing uses an OS-CSPRNG 6-digit PIN (`getrandom`) with constant-time comparison, 5-attempt rate limiting (60s lockout + PIN rotation), single-use PIN rotation after pairing, and 256-bit Bearer tokens across HTTP and WebSocket routes.
- **Transport & Storage Boundaries:** Mirrored filenames are sanitized and verified to stay within the target download directory; LAN range streaming disables HTTP redirects and bounds per-chunk reads; peer hostnames and track IDs are validated prior to URL construction.
- **Online Metadata Enrichment:** Cover artwork downloads restrict requests and redirects to HTTPS hosts on `mzstatic.com`, `coverartarchive.org`, and `archive.org`.
- **SQLite & Mobile Packaging:** Library folder removals escape SQL `LIKE` wildcards (`\`, `%`, `_`) and match on directory boundaries; Android packaging sets `android:allowBackup="false"`.
