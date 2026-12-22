#!/usr/bin/env bash
# The built app on an empty database of its own, for the Playwright run.
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/db.sh start
PATH="/Applications/Postgres.app/Contents/Versions/latest/bin:/opt/homebrew/opt/postgresql@18/bin:$PATH"
psql -q -h 127.0.0.1 -p 5439 -U blog -d postgres \
  -c "DROP DATABASE IF EXISTS blog_e2e WITH (FORCE)" -c "CREATE DATABASE blog_e2e"
DEV_AUTH=1 BLOG_BIND=127.0.0.1:3011 STATIC_DIR=frontend/dist RUST_LOG=error \
  DATABASE_URL=postgres://blog@127.0.0.1:5439/blog_e2e exec target/debug/blog-backend
