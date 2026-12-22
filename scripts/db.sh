#!/usr/bin/env bash
# The repo's own Postgres in .pg/, on loopback port 5439, apart from any other
# server on the machine. `db.sh start` creates it on first use; `db.sh stop`.
set -euo pipefail
cd "$(dirname "$0")/.."
data="$PWD/.pg/data"
port=5439
for dir in /Applications/Postgres.app/Contents/Versions/latest/bin /opt/homebrew/opt/postgresql@18/bin; do
  [ -x "$dir/initdb" ] && PATH="$dir:$PATH"
done

case "${1:-start}" in
  start)
    # CI has a server on the port already, as a service container.
    if ! pg_isready -q -h 127.0.0.1 -p "$port" 2>/dev/null; then
      command -v initdb >/dev/null || { echo "Postgres is missing: install Postgres.app" >&2; exit 1; }
      if [ ! -d "$data" ]; then
        mkdir -p .pg
        initdb -D "$data" -U blog -A trust -E UTF8 --locale=C >/dev/null
      fi
      pg_ctl -D "$data" -l .pg/log -w \
        -o "-p $port -c listen_addresses=127.0.0.1 -c unix_socket_directories=" start >/dev/null
    fi
    found=$(psql -h 127.0.0.1 -p "$port" -U blog -d postgres -Atc \
      "SELECT 1 FROM pg_database WHERE datname = 'blog'")
    [ "$found" = 1 ] || createdb -h 127.0.0.1 -p "$port" -U blog blog
    ;;
  stop) pg_ctl -D "$data" -m fast stop >/dev/null ;;
  *) echo "usage: db.sh start|stop" >&2; exit 2 ;;
esac
