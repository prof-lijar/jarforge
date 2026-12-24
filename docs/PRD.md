# Jarforge — Product Requirements Document (PRD)

Version 0.1 | 2026-12-24 | Status: planning, not implementation

## 1. Goal and users
Deliver a repeatable, lightweight Linux developer environment with user-controlled integrations and a secure dashboard, ready for a future autonomous software engineering team. First user: solo developer or small software team with a SuperJar device. Later: students, organizations and managed device fleets. Primary platform: Raspberry Pi-class ARM64 Linux with 8 GB RAM; secondary: Linux x86_64. Baseline OS compatibility and package versions validated at implementation time; no support promises for untested distributions.

### Goals / non-goals
- One installer and one command for setup; idempotent installations; clear version and health reports.
- Integrate GitHub, Supabase and Vercel CLIs using each provider's official authentication and user-selected project scopes.
- Browser dashboard usable from another device without exposing a public admin service.
- Organize independent Git projects and later run isolated AI development tasks.
- Not in v1: general cloud hosting, identity provider replacement, local heavyweight Supabase by default, model training or inference server, unattended production deployment, multi-tenant fleet management, full autonomous multi-agent implementation, arbitrary remote shell dashboard, secret extraction, or free third-party services.

## 2. Command interface (proposed)
| Command | Behavior |
|---|---|
| ./install.sh --plan | Detect platform and show intended operations, versions, storage and optional elevated requirements; no writes beyond temporary artifacts |
| ./install.sh | Check prerequisites, user confirmation for missing OS packages, fetch pinned verified Jarforge binary, install user-local when feasible |
| jarforge doctor [--json] | Check versions, architecture, disk, provider auth and connectivity without modifying projects; redact secrets |
| jarforge setup | Start temporary authenticated loopback web UI, print URL and documented SSH port-forward instructions for remote device |
| jarforge connect <github|supabase|vercel> | Launch supported provider-specific login in controlled adapter; wait for human approval; validate identity and status |
| jarforge status | Connection and project readiness report; no raw tokens |
| jarforge disconnect <provider> | Explain local removal vs provider-side revocation, ask before affecting existing user session; only scoped Jarforge profile |
| jarforge workspace add <name> | Register existing or explicitly approved test project mapping; validate canonical path and repository identity |
| jarforge workspace list | Print independent workspace paths and status |
| jarforge update / uninstall --plan | Show changes, preserve user repositories and outside-Jarforge credentials unless specifically approved |

These are interface targets, not currently shipped commands. No public install URL until first signed release.

## 3. Installer and runtime requirements
**P0 I-01:** detect Linux distro and architecture; reject unsupported platform precisely; verify available disk, non-root user and intended install paths. Do not modify boot config, firewall, global shell settings, apt sources, existing tool versions or login sessions without scope/confirmation. Plan shows conflicts and dependencies. Use isolated temporary directory and atomic rename; rollback owned files on failure. Reruns reuse valid installs and do not duplicate PATH entries.

**P0 I-02:** pin versions, source URLs, architecture and checksums in a manifest; verify release integrity according to each upstream channel. Prefer distro packages for foundational OS tools after explicit approval, trusted release artifacts for user-local binaries, official package channels for runtimes; don't run downloaded code before verification. Document supported versions/upgrade policy. Retry network failures safely, validate every command's exit status, report partial setup truthfully.

**P0 I-03:** standard profile Git, gh, Supabase CLI, Vercel CLI, curl/certificates, jq, unzip/tar, Node supported LTS / npm (pnpm optional project profile), Python3 + venv, build utilities as needed. Rust compiler/cargo optional for Rust projects; Jarforge distributed as prebuilt Rust binary. Local databases/containers, Docker/Podman, language-specific dependencies, editors and AI coding CLIs optional, not imposed. Test architecture and availability on ARM64. Avoid npm global installs under sudo and do not install an unsupported Vercel version.

**P0 I-04:** user-specific config under XDG_CONFIG_HOME/jarforge, data/state under XDG_STATE_HOME/jarforge, cache separate, binary in user-local bin or explicit location. Project files under user-selected workspace root (default ~/jarforge-workspaces). Never store credentials in project git or share logs with model services. Installer must not create account, charge, change production or start background daemon without consent. Uninstall only manifest-owned artifacts and retain source by default.

## 4. Authentication and integration contract
Each provider adapter owns a version and state machine: MissingCLI -> Disconnected -> AwaitingUser -> Verifying -> Connected or Error/Cancelled/Expired. A connection is only valid after a safe read-only CLI check succeeds and correct account/project is displayed, not merely because the user opened a URL. Auth session identifiers short-lived and bound to setup session. Concurrent attempts per provider serialize; cancel and expiry remove transient material without touching unrelated user sessions.

| Provider | Official path and intended verification | Notes |
|---|---|---|
| GitHub | gh auth login browser/device flow; gh auth status and safe identity lookup; configure git protocol/credential helper only with user consent | choose correct host/account and repo; scoped access, no token printing; gh configuration profile isolated where supported |
| Vercel | vercel login OAuth device flow; vercel whoami; project/team link/read check | user may sign up via official page; no auto billing/project creation; verify target team and preview vs production |
| Supabase | supabase login browser prompt or user-managed scoped PAT; safe project listing / link verification | browser login can grant broad access; prefer least necessary scoped token when practicable; do not collect passwords in dashboard; require explicit migration permissions and project link |

Use provider-supported browser/device authorization: dashboard displays verification URL and transient code to the actual user, not password collection; if user has no account provide official signup instructions and let user create the account. A browser link alone is not proof of authorization. Use bounded adapter-specific subprocess/PTY, typed commands and exit codes, no arbitrary command injection. Auth adapters must handle changes in prompt formats, denial, cancellation, expired codes, lack of local GUI, rate limits, missing service and re-auth. No auto retry if user denies.

## 5. Dashboard requirements
**P0 D-01:** single-user web UI embedded in Rust application (static asset bundle; responsive design). Setup opens loopback by default; use ephemeral random pairing secret, short-lived session, secure cookies, CSRF protection, allowed Host/Origin checks, CSP and no permissive CORS. Remote access via authorized tunnel/SSH port forwarding, no direct unauthenticated LAN listener. Refuse insecure public bind by default. Session expires/stops on close or explicit command; do not expose terminal output wholesale. No third-party tracking by default.

**P0 D-02:** setup flow with clear progress: Device -> Tools -> Connections -> Workspace -> Complete. Connection cards display installed version, account identity, status, project scopes, official connect/signup link and redacted actionable errors. Recheck, cancel and disconnect independently. Never display persistent access tokens (one-time user code permitted only while active). If setup is partly complete, preserve valid connections and show exactly what remains. Show current authorization and limitations, not a false Ready state.

**P1 D-03:** workspace detail page shows GitHub owner/repo/branch, Supabase project reference, Vercel project/team and target environment. Display local path, missing tools, last check and available operations. Device status and resource metrics compact. No production secrets in URLs or screenshots. Keyboard accessibility, responsive phone/tablet/desktop, visible focus, clear loading/empty/error states, minimize visual decoration.

## 6. Workspace and permission model
**P0 W-01:** named workspaces under explicit root, canonical path validation, reject traversal/symlink escape and unsafe remote origins; do not attach existing repo without user choosing it. Persist metadata in versioned SQLite or local config; store no raw credentials. Default read-only inspection after registration. Existing uncommitted files preserved; no destructive git commands, force push or history rewrite.

**P0 W-02:** separate authentication broker from agent tasks. Workers use a restricted project directory/branch/worktree and explicit operation capability; no unrestricted host credential mount. Use explicit remote/service allowlists and per-operation approval. Human may authorize a preview deployment, branch push or PR; actual production deployments, merges, secrets updates, infrastructure deletion, database migrations, paid resources require explicit approval and exact target. No silent changes to other existing projects. Denied requests fail closed; audit redacts secrets and user data.

**P1 W-03:** user-defined task tickets, workspace and branch locks, cancellation, cleanup with preserved diff and worktree on failure. Future isolated agent runtime: rootless container where supported, resource caps, constrained network/FS and injected short-lived scoped capabilities. A container's unrestricted shell is not equivalent to scoped access. Never run arbitrary third-party agents with owner's credentials. Pin agent/model adapters; assess local vs remote inference cost/data policies.

## 7. Future engineering team workflow (P2, not MVP)
- Planner translates requirements into small issues, acceptance checks and dependencies.
- Implementer works on its own branch/worktree, with access to approved project only.
- QA agent executes tests, lint, build and captures reproducible evidence without changing expectations to pass.
- Reviewer checks diff/security/dependencies, flags missing tests and suggests corrections; cannot approve its own changes.
- Orchestrator (Rust task broker) tracks states queued/running/blocked/review/approved/completed, leases, resource budgets and handoff. Human owns final approval; no agent self-approval or hidden production write. One agent end-to-end first, then parallel workers and recovery tests.

## 8. Data and security architecture
- Configuration: tools/version manifest, workspace mapping, allowed services, user consent and connection status. State/event log contains time, task ID, workspace, action, outcome and redacted diagnostic; no sensitive env values, auth headers, credential files or full provider response dumps.
- Credentials: native credential store when available; headless Linux fallback documented and permissions restricted to 0600/0700, preferably encrypted OS store or secret broker. Separate Jarforge profiles from existing sign-in; verify owner-controlled data paths; never commit .env, token files or browser states. If native CLI fallback writes a plaintext credential, disclose risk, secure permissions, avoid worker access, never silently opt into insecure storage.
- Connection manager never requests account passwords or bypasses 2FA/captcha. Use official device flows; honor provider access and scopes; disconnect and credential expiry don't affect unrelated accounts. UI must not impersonate provider login.
- Threat model: local untrusted process, malicious repo/worktree scripts, injected instructions in docs/dependencies, cross-site attacks on local UI, broad provider token misuse, supply-chain compromise, accidental production writes. Mitigation: strict trust boundary (repo content is untrusted), restricted process env, explicit authorization, no shell interpolation, rate limits, network/FS sandbox, pinned hashes, backups/rollback and redacted audit.

## 9. Performance and reliability targets (proposed, measure rather than claim)
- Manager idle RSS target <= 64 MiB on ARM64, excluding provider commands and optional workloads; no model loaded by default. Dashboard initial render target <= 2 seconds on local network; measure on target device. Tool installs measured independently of internet bandwidth; installer prints progress and disk estimate, no indefinite hangs. No background polling when setup ends.
- Failure recovery: interrupted downloads retry or rollback; expired auth restarts only selected provider; disk-full leaves existing install intact; program restart reads valid workspace metadata; project tasks keep all dirty changes; concurrency bounded by CPU/RAM. Use deterministic fixtures for offline tests.

## 10. Acceptance tests / release gates
| ID | Test | Pass condition |
|---|---|---|
| A1 | clean ARM64 supported OS, non-root user | plan/install/doctor succeed, version-pinned validated commands, no unexpected privileged changes |
| A2 | installer rerun and failure halfway | no duplicate config, preserve existing repo and auth, precise error and safe recovery |
| A3 | dashboard security and mobile | loopback only; invalid session/CSRF/origin rejected, responsive and keyboard usable |
| A4 | provider happy path on headless device | human official login for each; exact connected account shown, safe read check succeeds |
| A5 | provider denied/expired/wrong account | no Ready status; retry/cancel/re-auth scoped; never reveal tokens in logs or UI |
| A6 | workspace safe clone/link dry-run | selected sandbox repo and projects only; no unapproved creations, production writes or fees |
| A7 | harmless app smoke | build/test example on ARM64; preview deployment only after explicit approval; verify URL/health and remove test resources only if authorized |
| A8 | security regression | traversal, shell injection, untrusted repo instructions, token redaction, external bind, destructive commands and unauthorized writes fail closed |
| A9 | resource/upgrade rollback | measure idle and disk; preserve data/credentials; successful rollback of manager binary |
| A10 | future agent test | task reads issue, creates isolated branch, builds/tests, presents diff and stops before merge/production |

Mock providers first; run live tests only with designated disposable projects and human approval. CI unit tests for manifest and adapter states, integration tests with fake CLI commands, UI tests for onboarding, ARM64 device smoke tests, dependency/security scanning. Record version, architecture, results and known limitations. MVP does not ship before A1-A9 are verified for supported scope; A10 later.

## 11. Repository and development layout (proposed)

    jarforge/
      README.md
      docs/PROJECT_PROPOSAL.md
      docs/PRD.md
      install.sh                 # future bootstrap
      Cargo.toml                 # Rust workspace
      crates/cli/                # command and doctor
      crates/manager/            # local API, session and policies
      crates/integrations/       # typed CLI adapters
      crates/workspace/          # workspace/project boundary
      web/                       # local embedded dashboard assets
      manifests/                 # pinned platform tools
      tests/                     # fixtures and end-to-end smoke

Default branch: master. Work on feature branches, PR review, CI; never put secret material into public GitHub. Add license and contribution policy only after the maintainer chooses terms. Separate from SuperJar and Connector, optional integration contract later.

## 12. Roadmap and open decisions
1. M1 bootstrap and doctor proof on SuperJar ARM64. Confirm actual OS, resource budget, native install sources, supported versions and signature/hash support; decide package manager and release pipeline.
2. M2 build local dashboard and official GitHub/Vercel/Supabase login adapters, including headless flow, secure profiles and read-only validation. Verify each provider version via docs and controlled tests. Do not expose a public dashboard.
3. M3 workspace mappings + approvals + first real test app (designated sandbox). Decide local backend vs hosted Supabase and optional local container runtime. No production use until verified.
4. M4 select AI coding adapter(s), task policy and per-worker isolation; define agent evaluation with actual task fixtures.
5. M5 multi-agent team, durable task queue and observability; optional Connector integration and fleet support. Determine license, product naming clearance, potential managed offering and onboarding model.

Official sources: https://cli.github.com/manual/gh_auth_login ; https://vercel.com/docs/cli/login ; https://vercel.com/docs/cli ; https://supabase.com/docs/reference/cli/introduction ; https://supabase.com/docs/guides/platform/personal-access-tokens . Revalidate before implementation. See [project proposal](PROJECT_PROPOSAL.md).
