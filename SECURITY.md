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
- **Online Metadata & Lyrics Enrichment:** API requests and redirects are restricted to HTTPS hosts `lrclib.net`, `itunes.apple.com`, and `musicbrainz.org` with bounded response sizes (2 MiB); cover artwork downloads restrict requests and redirects to HTTPS hosts on `mzstatic.com`, `coverartarchive.org`, and `archive.org` (8 MiB cap). Sidecar lyrics imports enforce `.lrc`/`.txt` extensions, 2 MiB size caps, binary rejection, and refuse to write through symlinks. The **Auto-Tag** toggle is persisted locally and automatic LRCLIB lookups are skipped when the artist is missing or `Unknown Artist` (manual **Fetch Online** remains available).
- **Known Limitation — LAN transport is plain HTTP:** Bearer tokens and sync data are not encrypted in transit, and a paired peer's address is refreshed from mDNS announcements keyed by device ID. A hostile device on the same network could sniff or impersonate a paired peer and capture its token. Pair and sync only on networks you trust, and unpair a device if you suspect compromise. TLS with certificate pinning is the planned fix.
- **Sync Merge Hardening:** Incoming playlist timestamps are clamped to at most one day ahead so a peer cannot pin a playlist permanently; mirrored files are prefixed with the track ID so same-named tracks never overwrite each other; resumed downloads require a matching `Content-Range`; and cover downloads are read through a size-capped reader.
- **SQLite & Mobile Packaging:** The Android media service is not exported to other apps. Library folder removals escape SQL `LIKE` wildcards (`\`, `%`, `_`) and match on directory boundaries; Android packaging sets `android:allowBackup="false"`.
