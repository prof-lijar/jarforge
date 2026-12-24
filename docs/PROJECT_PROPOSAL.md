# Jarforge — Project Proposal

**Status:** v0.1 planning draft, 2026-12-24. No implementation or service connections yet.

## 1. Product vision
Jarforge turns a Linux-based edge device into a ready-to-use software engineering workspace. Install once, connect the services you already use, and give an approved human or AI developer team a consistent environment to build, test, review and deploy software. The first supported target is 64-bit Linux ARM64 on SuperJar devices; ordinary Linux AMD64 workstations are a secondary target. Jarforge is an independent open project, not part of the SuperJar monorepo.

**One-line pitch:** A local-first developer workspace for humans and AI software engineers.

## 2. Problem and opportunity
Setting up a full-stack development workstation requires package managers, tools, language runtimes, multiple account logins, credentials, local repositories, build environments, and deployment configuration. For AI agents, ad hoc setup introduces unpredictable failures, excessive permissions, conflicting versions, missing logs, and potentially destructive shared worktrees. Small teams and solo founders want repeatable infrastructure, not a new cloud IDE bill or lengthy manual configuration. Jarforge initially solves the environment and authorized integration problem rather than claiming to autonomously replace a whole engineering team.

## 3. Product boundaries
- SuperJar hardware: provides the always-on Linux compute environment.
- SuperJar Connector: provides authorized remote access to that device; it remains independent and is optional for Jarforge's local/SSH use.
- Jarforge: installs, checks and manages the toolchain; connects user-owned platforms; defines workspace/project boundaries; later orchestrates engineering work.
- GitHub: source control, collaboration, issues and pull requests. Supabase: database, auth, storage, backend and migrations. Vercel: preview/deployment. Users retain their own accounts, invoices, permissions and project ownership.
- AI coding backends: future optional provider adapters; no bundled model keys, not an alternative to existing Codex/Claude/etc subscriptions, no assumption of free unlimited inference.

## 4. Proposed architecture

    User browser (local or securely forwarded)
             | authenticated loopback dashboard
    jarforge CLI / Rust daemon (Axum + Tokio)
             | provider adapters, workspace metadata, policy & audit
      Git / gh      Supabase CLI      Vercel CLI
             | scoped, approved project operations
      Independent project directories / test environments
             | future task broker / engineering agents

Rust is the control plane, not the implementation language for every third-party tool. Bash is a minimal bootstrap: detects platform, validates release checksums, installs the version-pinned Jarforge binary, invokes its installer, and offers a doctor command. Native provider tools remain upstream binaries, pinned/verified per supported platform. Node LTS and a project manager, Python/venv, git, curl, CA certificates, jq, archive and build utilities form the base profile; Rust toolchain and extra languages are opt-in. Vercel's supported ARM64 standalone installer or a supported Node release can be used; Supabase CLI binary/installation must be checked for ARM64 and its remote command path separated from the optional local container stack. No heavy ML/CUDA or database containers installed by default.

## 5. First user experience
1. User downloads a published installer from a tagged release, reviews checksum and executes install.sh. No pipe-to-shell is required; plan/dry-run precedes system changes. Existing tools and credentials are preserved.
2. Run jarforge doctor: displays platform, available versions, missing tools and remediation.
3. Run jarforge setup: starts a temporary loopback-only dashboard with one-time link; for a headless device explicitly forward the local port over SSH or authorized Connector access. Do not expose a private control dashboard publicly.
4. The dashboard shows GitHub, Supabase and Vercel connection cards with tool status, account identity, Connect, Recheck, Disconnect and official signup link. Each user's browser approves the relevant provider login independently. Native CLI auth uses official flow, never an imitation login form. Successful provider auth is verified through the CLI.
5. User selects GitHub repository, backend project and deployment project; no automatic creation or billing. Jarforge records mappings and checks permissions, then a workspace is marked Ready. Production-impacting operations require explicit, project-specific authorization.
6. Future: task from dashboard -> planner -> implementation agent -> tests/review -> human shows diff/preview -> approved merge, migration or production deployment. All actions are logged without secrets.

## 6. MVP versus later
| Milestone | Deliverable | Exit criterion |
|---|---|---|
| M0 | Public repository, proposal, PRD | docs and direction reviewed |
| M1 | ARM64 bootstrap, Rust CLI, manifest, doctor | clean non-root install and repeat run, no destructive changes |
| M2 | Local dashboard + three real sign-in adapters | official user sign-in and identity checks on headless device; reconnect and revoke tested |
| M3 | Project workspace and policy, first harmless full-stack smoke | clone approved test repo, verify test project links, build/test, optionally deploy approved preview |
| M4 | Agent execution boundary and task/worktree broker | one agent on isolated branch/worktree, reproducible test log and reviewable diff |
| M5 | Multi-agent team and CI workflow | engineer, QA, reviewer and orchestrator on shared task model, explicit release approvals |

M1-M3 are the initial product. M4-M5 are the roadmap, not current capabilities. CI/preview tests should run with mocks by default; real accounts and real writes only in a designated sandbox with human approval. No production auto-deploy or migrations in the MVP.

## 7. Business and deployment strategy
Open-source public repository makes installer and security choices auditable (license to be selected explicitly before distribution). Run on a SuperJar edge device or an ordinary Linux machine; paid cloud provider usage and subscriptions remain the customer's responsibility. A future optional managed service may manage fleets, project policies or a model gateway, but is not required for the standalone MVP. This differentiates deployment from cloud-only IDEs: local ownership and a reusable workspace that can run without an always-open laptop. Network is required for GitHub, Vercel and hosted Supabase operations; offline code/project work remains possible.

## 8. Risks and decisions
| Risk | Mitigation |
|---|---|
| Credential leakage on a tiny Linux device | provider native secure storage when available; restricted permissions and dedicated workspace user; no token display, log, repo or LLM context |
| Agent with broad developer credentials | separate trusted integration process from untrusted workers; per-project allowlists and approvals, no host Git/CLI credentials mounted into agent containers |
| Provider OAuth differences, changing CLI interfaces | use supported provider flows with adapter contract tests; no UI scraping of private auth pages or password capture |
| ARM64 and limited RAM/storage | test official signed artifacts and resource budgets on target, optional local Supabase/Docker profile only |
| Supply chain | pin and verify binaries, transparent manifest, no arbitrary remote scripts; controlled updates and rollback |
| Multi-agent conflicts | per-task branch/worktree and locks, CI, reviewer gate; no force push or unattended production writes |

## 9. Sources (implementation must revalidate pinned versions)
- GitHub CLI auth: https://cli.github.com/manual/gh_auth_login
- Vercel CLI: https://vercel.com/docs/cli and https://vercel.com/docs/cli/login
- Vercel device flow: https://vercel.com/changelog/new-vercel-cli-login-flow
- Supabase CLI: https://supabase.com/docs/reference/cli/introduction
- Supabase access tokens: https://supabase.com/docs/guides/platform/personal-access-tokens

See [PRD](PRD.md) for requirements and measurable acceptance tests.
