# CLAUDE.md — nativelink-demo-rust

## This repo

**Purpose:** Task 2. The Bazel + rules_rust workspace that the GitHub App installs on. The app opens its setup PR here. CI and parallel agent sessions then build against the shared cache, with Bazel disk cache as the side-by-side baseline. Public.

**What lives here:**
- `.bazelversion`: empty until Phase 0 pins Bazel. Phase 0 also pins the rules_rust and Rust toolchain versions.
- `crates/`: Rust crates with enough targets to make cache hits measurable.
- `scripts/`: run cold and warm builds and parallel agent sessions.
- `.github/workflows/`: CI matrix using `nativelink-action` in self-hosted mode. Fork PRs build without the cache. Never use `pull_request_target`.
- `docs/DECISIONS.md`.

**What does not live here:** the app, deployment, benchmark harness, and demo talk track (`nativelink-shared-cache`). This repo stays a plain customer-like workspace so the setup PR shows the real diff a user would get.

**License:** Apache-2.0. Sample code that anyone can copy.

Phase numbers and gates come from the build plan. Record decisions in `docs/DECISIONS.md` when set.

## Context

Original block from the brief, amended 2026-12-01 with Phase 0 results. Evidence: [nativelink-shared-cache/docs/RECON.md](https://github.com/devarispbrown/nativelink-shared-cache/blob/main/docs/RECON.md).

```
CONTEXT — NativeLink take-home (VP of Product, Trace Machina)

WHO I AM: DeVaris Brown. Product leader who built CI/build products at Heroku
(Pipelines, CI, Build) and owned the Pants-to-Bazel migration at Twitter. The
audience is Trace Machina engineers (robotics + core platform) and the CEO.

THE ASSIGNMENT
- Task 2: Prototype a GitHub or GitLab Marketplace app for a self-service
  NativeLink deployment. Single docker/OCI container, not production-ready.
  Justify the choice. Demo to all engineers.
- Task 3: Propose a product overhaul for one aspect of the customer-facing
  experience. Justify scope and priority. Share the prioritization framework.
  The assignment titles it "Documentation": the output must read as a
  customer-facing doc and stand alone without Task 2.

WHAT ALREADY EXISTS (do not duplicate; extend)
- TraceMachina/nativelink-action: writes .bazelrc to point Bazel at NativeLink
  Cloud. Inputs api_key/account/prefix are required even for self-hosted use
  (e51b024); self-hosted works only with placeholder values plus explicit
  bes_url and bes_results_url, or Bazel exits 38 on the BES upload. Candidate
  upstream PR (patches/nativelink-action/) makes cache_url sufficient. No TLS
  client-cert inputs. Its attribution_url input talks to Trace Machina's
  private GitHub App, which does Cloud build attribution only.
  Config only, no container. ~2 stars.
- Docs (docs.nativelink.com): Quickstart, Verify your cache, Connect your
  build (Bazel, Buck2, Siso, Chromium, Pants, BuildStream, CMake/recc),
  stores incl. S3, TLS and auth, Troubleshooting, OSS vs Enterprise.
- No docs page covers GitHub Actions / CI. No doctor/check command exists.
- NativeLink v1.9.1 auth: mTLS only (TlsConfig.client_ca_file). No token or
  API-key auth server-side; x-nativelink-api-key is ignored. The released
  image ships no CA roots: S3/R2 stores need a mounted CA bundle and
  SSL_CERT_FILE.
- Pricing: Open Source (free, self-hosted, unlimited) -> Enterprise Tier 1/2
  (admin UI + build dashboards, MCP server, autoscaling, SSO, support).
  Confirmed by Trace Machina: the focus is self-hosted + Enterprise. They
  want to charge for a lightweight self-service product at some point.
  Cloud is out of scope.
- Positioning: "When agents write your code, your build system is the
  bottleneck."

THE BET
A GitHub App that sets up ONE self-hosted NativeLink container, protected by
mTLS, as a SHARED cache for CI and AI coding-agent sessions. Install the app
-> it opens a PR that wires the existing nativelink-action (self-hosted
mode) and agent setup files to that cache. Demo: parallel agent sessions + CI matrix share one warm
cache; Bazel disk-cache shown side by side as the honest baseline.
The app is an early version of the paid lightweight self-service product:
free to install, with a paid self-serve plan between OSS and Enterprise
(GitHub Marketplace paid plans are the likely payment rail).
Marketplace paid plans require Trace Machina's verified-publisher org,
monthly + annual billing, and should have 100+ installs; GitHub keeps 5%.
Per-unit pricing is per user, so the self-serve plan is flat-rate or per-seat.

NON-NEGOTIABLES
- Never invent config keys, flags or APIs. Verify against source and cite.
- Extend nativelink-action; never fork or replace it.
- Free PR receipt stays minimal (hit rate, time saved) and links to the
  upgrade path (paid self-serve, then Enterprise). Do not rebuild
  Enterprise features for free.
- Fork PRs: GitHub withholds secrets from them, so they build without the
  cache. Never use pull_request_target to work around this.
- No remote execution in the demo (the stock container has no toolchain).
- Every claim in docs or the demo is backed by a measured number or a link.
- US English. Direct prose. No marketing adjectives.
- The cache is never reachable without a client certificate. A missing or
  rejected cert fails the build, so fork PRs skip the cache step entirely.
- Receipt and benchmark numbers come from BEP BuildMetrics
  (actionSummary.runnerCount). Time saved is a measured wall-time difference,
  never an estimate.
- Host in US-East (Ashburn). Hosted runners span several Azure regions; say
  so when quoting latency.
- Agent support is what was measured (RECON "Q5 live test"): CI on 443;
  Copilot cloud agent on port 8443 (its firewall intercepts TLS on 443);
  local agent sessions on 443. Claude Code on the web is NOT supported (its
  gateway intercepts TLS on 443 and resets other ports). Codex is untested.
  Never claim more than this.

OUT OF SCOPE (MoSCoW "Won't"): GitLab, remote execution, multi-tenant
hosting, billing, autoscaling, production HA.
```

## Sibling repos

```
~/nativelink-takehome/
├── upstream/
│   ├── nativelink/            # fork: --check PR + Task 3 CI docs PR
│   └── nativelink-action/     # fork: self-hosted fix, if Phase 0 finds one is needed
├── nativelink-shared-cache/   # Task 2: app, deploy, bench, docs, demo (public)
├── nativelink-demo-rust/      # Task 2: Bazel + rules_rust workspace the app installs on (public)
└── nativelink-proposal/       # Task 3 + strategy: VOC, RICE, proposal, STRATEGY, 90 days (private)
```

| Repo | Local path | GitHub | Visibility | License |
|---|---|---|---|---|
| nativelink-shared-cache | `~/nativelink-takehome/nativelink-shared-cache` | https://github.com/devarispbrown/nativelink-shared-cache | public | FSL-1.1-Apache-2.0 |
| nativelink-demo-rust | `~/nativelink-takehome/nativelink-demo-rust` | https://github.com/devarispbrown/nativelink-demo-rust | public | Apache-2.0 |
| nativelink-proposal | `~/nativelink-takehome/nativelink-proposal` | https://github.com/devarispbrown/nativelink-proposal | private | none |
| nativelink (fork) | `~/nativelink-takehome/upstream/nativelink` (symlink to `~/Code/projects/nativelink`) | https://github.com/devarispbrown/nativelink | public fork | FSL-1.1-Apache-2.0 (upstream) |
| nativelink-action (fork) | `~/nativelink-takehome/upstream/nativelink-action` | https://github.com/devarispbrown/nativelink-action | public fork | BSL 1.1 per `LICENSE`; `package.json` says FSL-1.1-Apache-2.0 (unresolved upstream mismatch) |

Upstream forks: `upstream` remote points at TraceMachina with push disabled. Do not touch the `feat/config-named-unknown-fields` branch in the nativelink clone. Upstream contributions are branches on these forks, opened as PRs against TraceMachina. NativeLink's `CONTRIBUTING.md` requires signed commits.

Git: all remotes use the `github-personal` SSH alias (`git@github-personal:<owner>/<repo>.git`) and the `devarispbrown` account. Run `gh api user -q .login` before gh commands; switch with `gh auth switch -u devarispbrown` if it is not `devarispbrown`.

## Rules

- **Verify before claiming.** Check every config key, flag, API, and number against source code, docs, or a measured run before writing it down. If you cannot verify it, say so.
- **Cite sources in code comments.** When code depends on upstream behavior, add a comment with the file path and commit SHA (or docs URL) that proves it.
- **Record decisions in `docs/DECISIONS.md` as they are made.** One entry per decision: date, decision, alternatives, reason, source links.
- **Commit at each gate.** When a phase gate passes, commit with a message that names the gate.
- **Never commit secrets.** A gitleaks pre-commit hook blocks them. Do not bypass it with `--no-verify`.
