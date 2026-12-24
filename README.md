# Jarforge

**A local-first developer workspace for humans and AI software engineers.**

Jarforge is a proposed standalone Rust-powered Linux developer environment within the SuperJar ecosystem. The first milestone is a repeatable installer, developer toolchain, and secure local integration dashboard for GitHub, Supabase and Vercel. Later, Jarforge will support a coordinated AI engineering team with isolated workspaces and human-approved deployments.

Jarforge is separate from SuperJar and SuperJar Connector. Connector provides authorized remote access; Jarforge manages the development workspace. It can also operate on a supported Linux machine via local or SSH access.

## Documentation
- [Project proposal](docs/PROJECT_PROPOSAL.md)
- [Product requirements document (PRD)](docs/PRD.md)

## Status
Early development. Source bootstrap and read-only CLI inventory are implemented. Account integrations and autonomous agents are not implemented yet. The initial target is Linux ARM64, followed by x86_64. No credentials or private user information belong in this public repository.

## First development version (0.1.0)

Requires Linux ARM64 or x86_64 and a working Rust 1.85+ toolchain to build from source. The bootstrap installs **Jarforge only** into your user-local bin directory. It doesn't install third-party tools, log into providers, modify system packages or expose a web server.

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

Development checks: `cargo test --locked --offline`, `bash -n install.sh`. See the PRD for next milestones: verified installer artifacts and third-party provisioning, dashboard/native provider sign-in, workspace policy, and engineering agents.
