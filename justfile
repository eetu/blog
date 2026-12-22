# blog task runner. `just` with no args lists recipes.

yarn := "node " + justfile_directory() / "frontend/.yarn/releases/yarn-4.16.0.cjs"

default:
    @just --list

# Frontend packages.
install:
    cd frontend && {{yarn}} install

# The repo's own Postgres (.pg/, port 5439); created on first use.
db:
    scripts/db.sh start

db-stop:
    scripts/db.sh stop

# Database, backend (:3010) and frontend (:5173) together. Ctrl-C stops all three.
dev: db
    #!/usr/bin/env bash
    set -euo pipefail
    [ -f backend/.env ] || cp backend/.env.example backend/.env
    pids=""
    cleanup() {
        trap - INT TERM EXIT
        for p in $pids; do
            pkill -P "$p" 2>/dev/null || true
            kill "$p" 2>/dev/null || true
        done
        scripts/db.sh stop || true
    }
    trap cleanup INT TERM EXIT
    ( cd backend && exec bacon --headless -j run ) &
    pids="$pids $!"
    ( cd frontend && exec {{yarn}} dev ) &
    pids="$pids $!"
    wait

build:
    cd frontend && {{yarn}} build
    cargo build --release -p blog-backend

# Opens the release pull request, which ships itself once green: `just release 0.2.0`.
release version *flags:
    scripts/release.sh {{version}} {{flags}}

lint:
    cd frontend && {{yarn}} validate
    cargo clippy --workspace --all-targets -- -D warnings
    cargo fmt --all -- --check

# Unit tests, then the backend's integration tests.
test: db
    cd frontend && {{yarn}} test
    cargo build -p blog-backend
    cargo test --workspace -- --include-ignored

# The built app in Chrome.
test-e2e: db
    cd frontend && {{yarn}} build
    cargo build -p blog-backend
    cd frontend && {{yarn}} test:e2e
