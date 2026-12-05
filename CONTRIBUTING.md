# Contributing to Flamebaze

Thank you for your interest in contributing to Flamebaze! We welcome pull requests, bug reports, and suggestions.

---

## Clean-Room Engineering Policy

To preserve the intellectual property integrity of Flamebaze:
1. **Never copy or decompile source code** from proprietary Google services, Firebase SDK internals that are closed-source, or non-open binaries.
2. Contributions must be written from scratch using **clean-room principles** based strictly on:
   - Public open-source SDK repositories (e.g., `firebase-js-sdk`, `firebase-android-sdk`).
   - Official public API documentation and OpenAPI/Protobuf specifications.
   - Observable HTTP/WebSocket/gRPC network behavior and wire protocols.
3. **Trademark Policy**: Do not name crates, APIs, or binaries "Firebase". Use "Flamebaze" or "flamebaze-*" as project designations. Use "Firebase-compatible" solely when describing protocol compatibility.

---

## Development Setup

### Prerequisites
- **Rust Toolchain**: 1.78.0+ (installed via rustup; on Windows use the `x86_64-pc-windows-msvc` toolchain with Visual Studio Build Tools).
- **Node.js**: 20+ LTS and npm 10+.
- **Angular CLI**: Optional, or use `npm run` scripts inside `ui/`.
- **Windows Note**: If `make` is not installed (e.g. standard PowerShell), run the manual `npm` and `cargo` commands below directly, starting each service in its own terminal (`cargo run -p flamebaze-<service>-bin`).
- **Make**: GNU Make (recommended for the quick setup below).

### Quick Setup (Recommended)

If you have `make` installed, the Makefile handles everything — dependency installation, UI build order, and the correct `-bin` package names — so you don't have to remember them.

1. **First-time setup** (installs npm deps and builds the UI):
   ```bash
   make setup
   ```
2. **Build the full workspace** (UI + all Rust crates):
   ```bash
   make build
   ```
3. **Run all services:**
   ```bash
   make run-all
   ```
4. **Create your first admin:**
   ```bash
   make admin-create USER=myadmin
   ```
5. **Run the full CI check locally before pushing:**
   ```bash
   make check
   ```
6. **See all available commands:**
   ```bash
   make help
   ```

### Manual Setup (Alternative)

1. **Build the UI assets (required before compiling the console crate):**
   The `flamebaze-console` crate embeds the Angular SPA at compile time via `RustEmbed`. You must build the UI first, or the Rust build will fail:
   ```bash
   cd ui
   npm install
   npm run build
   cd ..
   ```
2. **Build all Rust crates and binaries:**
   ```bash
   cargo build --workspace
   ```
3. **Run all workspace tests:**
   ```bash
   cargo test --workspace
   ```
4. **Run linter and formatting checks:**
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace -- -D warnings
   ```

### Running Services in Dev Mode

> **Note:** The binary crates in `bins/` use a `-bin` suffix for their Cargo package name (e.g., `flamebaze-console-bin`) to avoid colliding with the library crates in `crates/` (e.g., `flamebaze-console`). The compiled binary is still named without the suffix.

Use `cargo run -p <package>-bin` to run individual services:

```bash
# Run the console service (port 4000)
cargo run -p flamebaze-console-bin

# Run auth service (port 9099)
cargo run -p flamebaze-auth-bin

# Run firestore service (port 8080)
cargo run -p flamebaze-flamestore-bin

# Run storage service (port 9199)
cargo run -p flamebaze-storage-bin

# Run functions gateway (port 5001)
cargo run -p flamebaze-functions-bin
```

To pass CLI subcommands, use `--` after the package name:

```bash
# Create an admin user
cargo run -p flamebaze-console-bin -- admin create myadmin

# List admins
cargo run -p flamebaze-console-bin -- admin list
```

### Developing the UI

```bash
cd ui
npm install
npm run start
```

The UI development server runs on `http://localhost:4200` and proxies `/api` requests to `http://localhost:4000` via `proxy.conf.json`.

---

## Repository Layout

```
crates/
  common/              # Shared traits (QuotaPolicy, AdminAuth), config, IDs, tracing
  rules/               # Security rules compilation engine (future)
  proto/               # Vendored protobuf definitions and generated types (future)
  auth/                # Auth service library and router
  firestore/           # Firestore service library and router
  firestore-store/     # Storage backend interface traits
  storage/             # Storage service library and router
  functions-gateway/   # Functions gateway and request router
  console/             # Console admin store, CLI commands, and embedded UI HTTP server
bins/                  # Standalone service binaries (flamebaze-auth, flamebaze-console, etc.)
ui/                    # Angular standalone SPA dashboard
workers/node-runner/   # Isolated execution runner for node functions
docs/                  # Architecture and configuration documentation
```

---

## Commit Guidelines (Conventional Commits)

Please write commit messages following the [Conventional Commits](https://www.conventionalcommits.org/) specification:
- `feat(auth): add email-password login verification`
- `fix(console): prevent timing attacks on session token lookup`
- `docs(config): document environment overrides`
- `test(firestore): add health check probe test`

---

## Pull Request Checklist

Before submitting a PR, ensure:
- [ ] `make check` passes.
- [ ] `cargo fmt --all -- --check` passes.
- [ ] `cargo clippy --workspace -- -D warnings` passes without warnings.
- [ ] `cargo test --workspace` passes.
- [ ] Any new configuration option is documented in `config.example.toml` and `docs/configuration.md`.
- [ ] Clean-room principles were adhered to.
