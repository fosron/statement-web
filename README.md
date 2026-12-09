# statement-web

Tiny static-file + data server for the 2026 company statement explorer.
Rust, no dependencies, single binary.

## What it serves

| Route | Response |
|:--|:--|
| `GET /health` | `200 ok` (always public) |
| `GET /login` | passcode page |
| `POST /login` | sets an HttpOnly session cookie |
| `GET /logout` | clears the cookie |
| `GET /` | `static/app.html` (requires session) |
| `GET /data.js` | `window.STATEMENT = <contents of $DATA_DIR/statement.json>;` |
| `GET /statement.json` | raw data file, if present |

When `PASSCODE` is set, every route except `/health` and `/login` redirects to
`/login` without a valid session cookie. Sessions live in memory (7-day cookie),
so a restart logs everyone out. Empty `PASSCODE` disables the gate.

The data file is **not** in this repository. The server reads it from
`$DATA_DIR/statement.json` (default `/data/statement.json`) on every request, so
uploading a new file needs no rebuild or restart.

If the file is missing the app still loads and shows an empty state.

## Local run

```bash
cargo run --manifest-path server/Cargo.toml
# in another shell
curl -s localhost:8000/health
```

Point it at data elsewhere, and optionally require a passcode:

```bash
DATA_DIR=./data STATIC_DIR=./static PORT=8000 PASSCODE=secret \
  cargo run --manifest-path server/Cargo.toml
```

## Docker

```bash
docker build -t statement-web .
docker run --rm -p 8000:8000 -v "$PWD/data:/data:ro" statement-web
```

## Deploy on Coolify (pi4b)

Per `coolify_flow.md`:

1. **Projects → Test → production → + New Resource → Application**
2. Source: **Public Repository** → `https://github.com/fosron/statement-web`, branch `main`
3. Server: `pi4b`
4. Build pack: **Dockerfile**
5. Ports exposes: `8000`
6. Domains: `https://statement.home.fosron.com` (https, no path, no port)
7. **Persistent Storage**: name `data`, mount path `/data`
8. **Environment Variables**: `TZ=Europe/Vilnius`, `PASSCODE=<secret>` (mark as secret)
9. Health check: enabled, path `/health`, port `8000`, scheme `http`, code `200`
10. Deploy, follow logs until healthy

No GitHub webhook auto-deploy — push, then hit **Deploy** in Coolify.

The app has its own passcode screen; no proxy-level auth needed. Keep `PASSCODE`
only in Coolify's environment variables (never in this repo).

## Upload the data (manual, never committed)

From the machine that has `statement.json`:

```bash
./scripts/push-data.sh <coolify-app-uuid>
```

The script copies the file to `pi4b`, finds the running container by its
Coolify label, and `docker cp`s it into `/data` inside the mounted volume.
Because the server reads the file per request, the new data is live
immediately.

Find the UUID in Coolify: open the app, it is the last path segment of the URL.

## Deployed

| | |
|:--|:--|
| URL | https://statement.home.fosron.com |
| Coolify app | `jshaq8vtqx7g1btvgwcsckpb` — project `Test` / `production`, server `pi4b` |
| Volume | `jshaq8vtqx7g1btvgwcsckpb-data` mounted at `/data` |
| Data file | `/data/statement.json` — uploaded manually, never committed |

Push new data after exporting a fresh statement:

```bash
./scripts/push-data.sh jshaq8vtqx7g1btvgwcsckpb ../statement-2026/statement.json
```

The server reads the file on every `/data.js` request, so no redeploy is needed.

## Layout

```
Dockerfile            multi-stage, non-root, curl for health checks
server/               Rust server (std only, no crates)
static/app.html       the explorer UI
scripts/push-data.sh  manual data upload
```
