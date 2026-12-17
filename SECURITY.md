# Security policy

Please report vulnerabilities privately through
[GitHub Security Advisories](https://github.com/rmhstudios/steam/security/advisories/new)
rather than in a public issue. Include steps to reproduce and the affected
version (the release tag, e.g. `v0.1.0-build.42`).

Only the latest release is supported.

## Scope

These are in scope:

- Anything that exposes credentials or tokens: refresh tokens, Steam Guard
  data, passwords in memory or logs.
- Downloads or installs that write outside the chosen library folder, or that
  accept data failing hash verification.
- TLS or certificate-validation weaknesses.
- Crashes or memory exhaustion triggered by data from Steam servers, the CDN
  or other users (chat messages, persona names).

Bugs in Steam's own services are out of scope. Report those to
[Valve on HackerOne](https://hackerone.com/valve).
