# Jarforge

**A local-first developer workspace for humans and AI software engineers.**

Jarforge is a proposed standalone Rust-powered Linux developer environment within the SuperJar ecosystem. The first milestone is a repeatable installer, developer toolchain, and secure local integration dashboard for GitHub, Supabase and Vercel. Later, Jarforge will support a coordinated AI engineering team with isolated workspaces and human-approved deployments.

Jarforge is separate from SuperJar and SuperJar Connector. Connector provides authorized remote access; Jarforge manages the development workspace. It can also operate on a supported Linux machine via local or SSH access.

## Documentation
- [Project proposal](docs/PROJECT_PROPOSAL.md)
- [Product requirements document (PRD)](docs/PRD.md)

## Status
Early development. Source bootstrap and read-only CLI inventory are implemented. The local setup dashboard and official interactive terminal sign-in adapters are implemented as a developer preview; live account verification remains pending. Autonomous agents are not implemented yet. The initial target is Linux ARM64, followed by x86_64. No credentials or private user information belong in this public repository.

## First development version (0.1.0)

Requires Linux ARM64 or x86_64 and a working Rust 1.85+ toolchain to build from source. The bootstrap installs Jarforge into your user-local bin directory. With `--tools`, it also installs a checksum-pinned managed bundle of GitHub CLI, Supabase CLI, native Vercel CLI and Node/npm into an isolated user-owned prefix. It does not log into providers, modify system packages or start a web server automatically.

```sh
git clone https://github.com/prof-lijar/jarforge.git
cd jarforge
./install.sh --plan
./install.sh --install
~/.local/bin/jarforge doctor
~/.local/bin/jarforge doctor --json
~/.local/bin/jarforge plan
```

`doctor --strict` exits with status 2 when a core tool is missing or the platform is unsupported. The inventory checks executable availability, not supported-version or provider authentication. Optional tools are not required. The source bootstrap refuses an existing different binary unless `--replace` is given, and supports a separate absolute `--bin-dir` for testing. No shell profile is modified.

Development checks: `cargo fetch --locked && cargo test --locked --offline`, `bash -n install.sh`. See the PRD for next milestones: verified installer artifacts and third-party provisioning, dashboard/native provider sign-in, workspace policy, and engineering agents.

### Managed provider tools (optional)

```sh
./install.sh --plan --tools
./install.sh --install --tools
# Use the managed toolchain in this shell, not globally:
export PATH="${XDG_DATA_HOME:-$HOME/.local/share}/jarforge/toolchain/current/bin:$PATH"
jarforge doctor
```

Or run `scripts/provision-tools.sh --plan` / `--apply` independently. The lock covers glibc Linux x86-64 and ARM64; it uses exact official GitHub release hashes, npm dist.integrity and Node distribution hashes. Existing system CLI installations, login sessions and shell startup files are untouched. No npm lifecycle scripts, sudo, or third-party remote shell installers. Git, Python, curl, CA certificates, jq, tar, unzip, xz and basic OS utilities must be supplied by the host OS; this prototype never installs system packages automatically. The managed bundle is not automatically used by existing agents; opt into the separate PATH. Provider account sign-in remains a later step.

The release lock is reviewed periodically for security updates, then tested on both architectures before it changes. See [toolchain provenance](docs/TOOLCHAIN.md).

### Local setup and connections (developer preview)

```sh
jarforge setup
```

Open the temporary loopback URL the CLI prints; the session expires after fifteen minutes idle. For a headless device use an authorized SSH port forward of the exact printed port. The browser shows device/tool status and connection cards. It never collects passwords or persistent tokens. Copy the provider command shown on each card and run it in your terminal:

```sh
jarforge connect github
jarforge connect supabase
jarforge connect vercel
jarforge verify github
jarforge connections
```

Each connect command explicitly requests confirmation, runs the official interactive CLI login (provider browser/device flow), and verifies read-only access in a dedicated private Jarforge configuration profile. The dashboard's Refresh button displays the last verified account/status; it does not start a login itself or imply permission to deploy. Verify on demand to refresh status. Native provider login may grant broad access; evaluate provider consent carefully. Credential-store fallbacks may be plaintext within a user-only profile directory; this preview is not a credential broker for untrusted agents. No production or project writes are included. Live-account end-to-end testing and direct dashboard device-code dispatch are still pending.

### Prebuilt development binaries

Each successful **Prebuilt binaries** GitHub Actions run attaches native Linux ARM64 and x86-64 development binaries with SHA256 manifests. These are CI artifacts, not signed stable releases. Choose the artifact from the exact trusted commit and verify the digest against that artifact's manifest. A checksum authenticates bytes only relative to a trusted digest; an arbitrary downloaded checksum does not establish publisher identity.

From a trusted Jarforge checkout, install the downloaded binary without a Rust compiler:

```sh
./install.sh --plan --binary /absolute/path/to/jarforge-linux-aarch64 --sha256 <trusted-sha256>
./install.sh --install --binary /absolute/path/to/jarforge-linux-aarch64 --sha256 <trusted-sha256> --tools
```

Use the x86-64 artifact on x86-64 Linux. The local installer refuses a corrupt digest before execution and retains any existing different installation unless explicit replacement is requested. The host still needs the baseline OS tools described above.


### Register existing workspaces

Jarforge can record an existing local GitHub checkout in its private per-user registry. It never clones, changes, executes, pushes, or deploys the repository during registration, and registration does not grant an agent access.

```sh
jarforge workspace add demo /absolute/canonical/path/to/demo
jarforge workspace list
```

Use the actual Git root and an uncredentialed `https://github.com/owner/repo` or `git@github.com:owner/repo` origin. Symlink paths, nested paths, duplicate names, and origins containing secrets are rejected. Refresh the local dashboard to see the registry and whether each recorded path is still available. Path availability is not a verification of current Git origin or any cloud authorization. Supabase/Vercel project mapping and agent task permissions come later.

### Review the dashboard

Successful **Dashboard browser smoke** runs attach desktop and mobile screenshots using a disposable example project and mock tool versions. The screenshots show the actual rendered UI but no real provider account or user data. This browser test exercises workspace display, refresh, and missing-session behavior without calling any provider.
