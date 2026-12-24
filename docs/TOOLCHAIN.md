# Managed toolchain (development preview)

The initial glibc Linux bundle pins gh 2.108.0, Supabase CLI 3.8.0, native Vercel CLI 69.10.0, Node LTS 24.24.0, and jq 1.8.2, each for x86-64 and ARM64. This is a development lock, not a promise of current security forever. Git and other base utilities are deliberately host OS prerequisites, not automatically modified. Vercel's standalone native CLI does not require a global npm package; Node is included for application development. Local Supabase containers remain opt-in.

Sources verified on 2026-12-24:
- GitHub release asset metadata and upstream checksums: https://api.github.com/repos/cli/cli/releases/tags/v2.108.0
- Supabase release asset metadata: https://api.github.com/repos/supabase/cli/releases/tags/v3.8.0
- Vercel official installer/package naming: https://vercel.com/setup.sh and https://vercel.com/docs/cli
- Exact native package integrity: https://registry.npmjs.org/@vercel/vc-native-linux-x64/69.10.0 and https://registry.npmjs.org/@vercel/vc-native-linux-arm64/69.10.0
- jq release asset metadata: https://api.github.com/repos/jqlang/jq/releases/tags/jq-1.8.2
- Node official distribution hashes: https://nodejs.org/dist/v24.24.0/SHASUMS256.txt

The lock pins digests from these official HTTPS sources; it does not independently verify an upstream signature. No executable is run before its archive integrity matches. The package installer does not run remote shell scripts or npm lifecycle scripts. Extraction is in a temporary Jarforge-owned directory. A failed download or checksum does not activate any release. The active pointer is switched only after all version checks succeed. Existing system tools and provider authentication are not touched. The optional provisioner verifies the previously installed executable contents on rerun and refuses unexpected current pointers. Full package integrity after installation is not asserted (Node includes additional files). An update creates a separate release and retains older releases for recovery; no automatic deletion.

## Test without altering the user's system
```bash
scripts/provision-tools.sh --plan --root /tmp/jarforge-example
scripts/provision-tools.sh --apply --root /tmp/jarforge-example
export PATH="/tmp/jarforge-example/current/bin:$PATH"
jarforge doctor
```

Installation downloads large binaries; network, disk and glibc compatibility matter. Base utilities and network are required; if download is blocked, keep existing tools and report the failure. Never source arbitrary unverified archives, or disable integrity checks. A future release will add signed Jarforge binaries so a Rust compiler is not required on the device.
