# Security policy

## Supported versions

The `master` branch and the rolling `latest` GitHub Release are supported. Security fixes are applied to the default branch first.

## Reporting a vulnerability

Do not disclose security vulnerabilities in public GitHub issues.

Please report privately through GitHub's private security advisory workflow for
this repository when available, or contact the maintainer through the channels
listed on <https://github.com/hieudoanm>.

Include reproduction steps, affected versions or commits, platform details, and
any relevant logs with secrets and personal data removed.

## Security posture

OpenVM downloads and installs executable runtimes — supply-chain integrity is
the core security concern:

- downloads are fetched over HTTPS from upstream vendor sources;
- checksums/signatures are verified where upstreams provide them, and
  verification failures must abort installation loudly;
- shims execute the exact pinned version — resolution bugs are security bugs;
- no telemetry; user state lives only under `~/.ovm`.

## Sensitive areas

Extra review is required for changes involving:

- download URL construction and mirror/offline behavior;
- checksum verification and archive extraction (path traversal in archives);
- shim dispatch and PATH rewriting;
- lockfile parsing and version resolution semantics;
- `prune` and other destructive commands, which must stay opt-in.
