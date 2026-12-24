# Jarforge

**A local-first developer workspace for humans and AI software engineers.**

Jarforge is a proposed standalone Rust-powered Linux developer environment within the SuperJar ecosystem. The first milestone is a repeatable installer, developer toolchain, and secure local integration dashboard for GitHub, Supabase and Vercel. Later, Jarforge will support a coordinated AI engineering team with isolated workspaces and human-approved deployments.

Jarforge is separate from SuperJar and SuperJar Connector. Connector provides authorized remote access; Jarforge manages the development workspace. It can also operate on a supported Linux machine via local or SSH access.

## Documentation
- [Project proposal](docs/PROJECT_PROPOSAL.md)
- [Product requirements document (PRD)](docs/PRD.md)

## Status
Early development. Source bootstrap and read-only CLI inventory are implemented. The local setup dashboard, fresh-profile GitHub browser sign-in preview and official interactive terminal sign-in adapters are implemented; live account verification remains pending. Autonomous agents are not implemented yet. The initial target is Linux ARM64, followed by x86_64. No credentials or private user information belong in this public repository.

## Development preview (0.1.1)

Requires Linux ARM64 or x86_64 and a working Rust 1.85+ toolchain to build from source. The bootstrap installs Jarforge into your user-local bin directory. With `--tools`, it also installs a checksum-pinned managed bundle of GitHub CLI, Supabase CLI, native Vercel CLI, Node/npm and jq into an isolated user-owned prefix. It does not log into providers, modify system packages or start a web server automatically.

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

### Complete uninstall (v0.1.1+)

Stop all Jarforge dashboard, setup, connection and installation sessions first.
Run the installed manager (use its exact path if it is not on PATH):

```sh
~/.local/bin/jarforge uninstall          # read-only removal plan
~/.local/bin/jarforge uninstall --yes    # confirm and remove Jarforge
```

This removes the running user-local Jarforge executable, its recognized managed
toolchain at `$XDG_DATA_HOME/jarforge/toolchain` (default
`~/.local/share/jarforge/toolchain`), and Jarforge-only connection profiles and
workspace registration under `$XDG_CONFIG_HOME/jarforge` (default
`~/.config/jarforge`). It preserves actual project directories, other tools,
system packages, general provider configuration and unknown files. Local
Jarforge login profiles are removed; revoke any outstanding cloud authorization
using the provider's account settings. A custom toolchain installed separately
with `provision-tools.sh --root` needs separate review; the manager cannot infer
that location. If an ownership check or active lock fails, nothing is removed.

Version 0.1.0 did not include this command. Upgrade the manager to 0.1.1 with the
verified installer and `--replace` before running it.

### Managed provider tools (optional)

```sh
./install.sh --plan --tools
./install.sh --install --tools
# Use the managed toolchain in this shell, not globally:
export PATH="${XDG_DATA_HOME:-$HOME/.local/share}/jarforge/toolchain/current/bin:$PATH"
jarforge doctor
```

Or run `scripts/provision-tools.sh --plan` / `--apply` independently. The lock covers glibc Linux x86-64 and ARM64; it uses exact official GitHub release hashes, npm dist.integrity and Node distribution hashes. Existing system CLI installations, login sessions and shell startup files are untouched. No npm lifecycle scripts, sudo, or third-party remote shell installers. Git, Python, curl, CA certificates, tar, unzip, xz and basic OS utilities must be supplied by the host OS; this prototype never installs system packages automatically. The managed bundle is not automatically used by existing agents; opt into the separate PATH. Provider account sign-in remains a later step.

The release lock is reviewed periodically for security updates, then tested on both architectures before it changes. See [toolchain provenance](docs/TOOLCHAIN.md).

### Local setup and connections (developer preview)

```sh
jarforge setup
```

Open the temporary loopback URL the CLI prints; the session expires after fifteen minutes idle. For a headless device use an authorized SSH port forward of the exact printed port. The browser shows device/tool status and connection cards. It never collects passwords or persistent tokens. For a fresh GitHub profile, **Start GitHub browser sign-in** launches the official native gh device flow, displays its short one-time user code and links only to GitHub's device verification page. Complete authorization yourself. Existing GitHub profiles and Supabase/Vercel still use the provider command shown on the card:

```sh
jarforge connect github
jarforge connect supabase
jarforge connect vercel
jarforge verify github
jarforge connections
```

Each connect command explicitly requests confirmation, runs the official interactive CLI login (provider browser/device flow), and verifies read-only access in a dedicated private Jarforge configuration profile. The dashboard's Refresh button displays the last verified account/status; it does not imply permission to deploy. The browser's explicit GitHub start action is the only login initiated from the dashboard; raw provider output and persistent credentials are never exposed. After a profile exists, the dashboard's **Verify account** button runs the provider's same read-only native check in that private profile; no background cloud checks start without your action. Native provider login may grant broad access; evaluate provider consent carefully. Credential-store fallbacks may be plaintext within a user-only profile directory; this preview is not a credential broker for untrusted agents. No production or project writes are included. The GitHub browser flow is tested against a deterministic fake native CLI (including cancellation, code redaction, and concurrent operation locking); real GitHub authorization is not yet verified. If the CLI output format changes or the isolated profile already exists, use the terminal flow. Direct browser initiation for Supabase/Vercel remains pending. Cancellation stops the pending initial native process; a verification already underway is not interrupted. If cancellation races with provider consent, the private profile may contain credentials and should be verified in the terminal; no previous profile is overwritten.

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

Successful **Dashboard browser smoke** runs attach desktop and mobile screenshots using a disposable example project and mock tool versions. The screenshots show the actual rendered UI, including a mock connected GitHub state, but no real provider account or user data. This browser test exercises workspace display, refresh, and missing-session behavior without calling any provider.

### Try an actual local full-stack project

[Local starter](examples/local-starter/) is a small, zero-dependency Node.js frontend and API for testing the installed toolchain. The ARM64/x86-64 managed-toolchain workflow builds Jarforge, registers a disposable Git checkout of this example, then runs the actual local HTTP tests using the bundled Node. No provider login or deployment is required.
