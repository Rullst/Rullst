# Deploy to a Linux VM

This page is the shared part of the four provider guides
([Hetzner Cloud](deploy-hetzner.md), [DigitalOcean](deploy-digitalocean.md),
[Oracle Cloud](deploy-oracle-cloud.md) and [Google Cloud](deploy-google-cloud.md)).
It explains what happens on a virtual machine (VM) once you have one, in the
order you will do it. Each provider guide covers only what is different: how to
create the machine, open the firewall and point DNS.

If you have never run a server before, read this page once from top to bottom
first. Nothing here is specific to one company.

## What you will end up with

```text
Internet --> 80/443 --> Caddy (HTTPS, certificates) --> your Rullst app (port 3000)
                                                              |
                                                       database volume
```

- One VM running Linux (Debian or Ubuntu are the easiest to follow).
- A container engine: Docker or Podman.
- Two containers started by one file: your application and
  [Caddy](https://caddyserver.com/docs/), a web server that asks for and renews
  HTTPS certificates by itself.
- Only ports 22 (SSH), 80 and 443 reachable from the internet. The application
  port (3000) is never opened to the internet; only Caddy talks to it.

## 1. Generate the deployment files

In your project, on your own computer:

```bash
cargo rullst deploy
```

For a plain Linux VM this writes three files and does not contact any provider:

| File | Purpose |
| :--- | :--- |
| `Dockerfile` | Builds the release binary in a build stage (with a separate dependency-cache layer, so later builds are faster) and copies it into a small runtime image that runs as a non-root user. Another build stage writes Brotli (`.br`) and Zstandard (`.zst`) copies of the text files in `static/`, as `cargo rullst build` does, so the app sends them compressed. |
| `compose.yaml` | Describes the two containers (your app and Caddy), the private network between them and the volumes. The app reads its settings from `.env.production` and keeps its data in the `app_data` volume. It works with `docker compose` and with `podman compose`. |
| `Caddyfile` | Tells Caddy to serve the domain in the `DOMAIN` variable, to forward requests to the application and to compress its pages with Zstandard or gzip (see "Compression" in section 6). |

It also adds the Caddy container's fixed address to `[security]
trusted_proxies` in `Rullst.toml` (see section 5), and prints the next steps.
Existing files are kept: it writes each file only when it is missing.

Open all three and read them. They are a starting point, and you are the one
who deploys them. Do not commit files that contain secrets (see section 5).

The existing generated `Dockerfile` has a note you should keep in mind: run
`db:migrate` once as its own job before you start or replace the application
(see [migrations](tutorials/26-one-click-paas-deploy.md#startup-migrations)).

## 2. Create the VM and the DNS record

Follow your provider guide. In every case you need:

- **Size.** A small application (one process, SQLite or a small PostgreSQL)
  runs on 1 to 2 virtual CPUs and 1 to 2 GB of memory. The first image build
  can need more memory than running the app, so either add a swap file on the
  VM (see the note below), build the image on your own computer, or build it in
  CI and only pull it on the VM. Check each provider's current pricing and
  free-tier limits; they change.
- **Firewall.** Allow inbound TCP 22, 80 and 443 only (and UDP 443 if you
  want HTTP/3). Everything else stays closed.
- **SSH key.** Create the VM with your public SSH key and log in with
  `ssh <user>@<ip-address>`. Do not enable password logins.
- **DNS.** At your domain registrar or DNS host create an `A` record (and an
  `AAAA` record if the VM has an IPv6 address) for your domain pointing to the
  VM's public IP address. Caddy can only get a certificate after this record
  works, so check it with `dig +short your-domain.example` first.

> **Swap file (small VMs only).** If a build is killed with "out of memory",
> create a swap file once: `sudo fallocate -l 2G /swapfile && sudo chmod 600
> /swapfile && sudo mkswap /swapfile && sudo swapon /swapfile`. Add it to
> `/etc/fstab` to keep it after a reboot.

## 3. Install Docker or Podman on the VM

Use the official instructions for your distribution, so you get supported
packages:

- Docker Engine and the Compose plugin:
  <https://docs.docker.com/engine/install/>
- Podman: <https://podman.io/docs/installation> (on Debian and Ubuntu,
  `sudo apt install podman podman-compose` is enough; check that your release
  ships a recent version).

Check that it works:

```bash
docker compose version      # or: podman compose version
```

The commands below run `docker` without `sudo`. For that, add your user to the
`docker` group once (`sudo usermod -aG docker $USER`, then log in again);
members of that group can control the host as root, so add only yourself.
Podman runs rootless as your normal user and needs no group.

## 4. Get the application onto the VM

There are two simple ways. Pick one.

**A. Copy the source and build on the VM.** Easiest, but needs enough memory
(see the swap note above):

```bash
# on your computer, from the project directory
rsync -av --exclude target --exclude .git --exclude '.env*' ./ <user>@<ip>:~/app/
```

**B. Build the image elsewhere and move it.** Faster to start on a tiny VM:

```bash
# on your computer
docker build -t my-app:2026-10-29 .
docker save my-app:2026-10-29 | gzip | ssh <user>@<ip> 'gunzip | docker load'
scp compose.yaml Caddyfile <user>@<ip>:~/app/
```

The generated `compose.yaml` builds the `app` service from the source
(`build: .`), which is not on the VM in this case. Add an `image:` line with
your tag under `app:` so Compose uses the image you loaded:

```yaml
services:
  app:
    image: my-app:2026-10-29
    build: .
```

Then start it without `--build` in step 6 (`docker compose up -d`).

If your computer and the VM have different CPU architectures (for example an
Apple Silicon laptop and an x86-64 VM, or an x86-64 laptop and an ARM VM), add
`--platform linux/amd64` or `--platform linux/arm64` to `docker build` so the
image matches the VM. A private registry (Docker Hub, GitHub Container
Registry, or your provider's) also works and replaces `docker save`/`load`.

## 5. Production settings that matter

Put these in a file on the VM named `.env.production`, next to
`compose.yaml` (never commit it, and keep it readable only by you:
`chmod 600 .env.production`). The generated `compose.yaml` passes it to the
`app` service, and Compose refuses to start while the file is missing:

| Setting | Why |
| :--- | :--- |
| `RULLST_ENV=production` | Turns on the production behavior: Secure cookies, strict headers, and a refusal to start with unsafe configuration. The generated `Dockerfile` and `compose.yaml` already set it; keep it in this file too, so `deploy:doctor` (below) checks the environment you deploy. |
| `APP_KEY=<long random value>` | The application secret that protects sessions. Create one with `openssl rand -hex 32`. Never reuse a development value. |
| `DATABASE_URL=...` | For SQLite (the starters' default) the `Dockerfile` that `cargo rullst deploy` writes already points it at `/app/data/rullst.db`, inside the `app_data` volume; leave it out. A `Dockerfile` from an earlier `deploy` or `dockerize` may lack that line (`deploy` warns): add `ENV DATABASE_URL=sqlite:///app/data/rullst.db?mode=rwc` to its last stage, or set it here. For PostgreSQL or MySQL, the connection URL of your database. |
| Other secrets | Mail, payment and AI keys also go here, as environment variables, never in the source or the image. |

Where the CLI is installed (usually your computer, in the project directory),
`cargo rullst deploy:doctor --env-file .env.production` checks a copy of this
file and `Rullst.toml` without sending them anywhere; it exits with an error
when, for example, `RULLST_ENV` or `APP_KEY` is missing or a placeholder (see
[Local Deployment Configuration Diagnostic](deployment-diagnostic.md)).

**Trusted proxy.** Every request reaches your application through Caddy, so
the application sees Caddy's address as the visitor's address. Rate limits and
logs would treat all visitors as one. `cargo rullst deploy` already told
Rullst to trust Caddy in `Rullst.toml` (if the list existed, it left it
unchanged and printed a warning; then add the address yourself):

```toml
[security]
trusted_proxies = ["172.31.250.10"]
```

Use the fixed address that `compose.yaml` gives the Caddy container (read it in
the file, and keep the two in step). List only your own proxy: any machine in
that list can choose the client address. Background:
[Client addresses behind the proxy](tutorials/26-one-click-paas-deploy.md#client-addresses-behind-the-proxy).

**Health checks.** Starters created by `cargo rullst new` answer `GET /health`
(the process is alive) and `GET /ready` (the application is ready for
traffic). Anyone can request them, so their JSON names no Rullst version;
`health_router_with_version` adds your application's version as
`app_version`. Use them for monitoring:

```bash
curl -fsS https://your-domain.example/health
```

**Optional monitor token.** If you enable the opt-in monitoring endpoint, set
`RULLST_MONITOR_TOKENS` in the same file and read
[Production monitoring](production-monitoring.md) first. It is off by default;
do not publish its token.

## 6. Start it

Caddy serves the domain in the `DOMAIN` variable. Put it in a file named
`.env` next to `compose.yaml` (Compose reads it for the variables in the file;
it holds no secrets), or write `DOMAIN=your-domain.example` before each
command:

```bash
echo 'DOMAIN=your-domain.example' > .env
```

**Rootless Podman** cannot listen on ports below 1024 by default. Allow it
once: `echo 'net.ipv4.ip_unprivileged_port_start=80' | sudo tee
/etc/sysctl.d/99-rullst-ports.conf && sudo sysctl --system`. Docker and
rootful Podman need nothing. Rootless containers also belong to your login:
run `sudo loginctl enable-linger $USER` once so they keep running after you log
out. Docker starts the containers again after a reboot (`restart:
unless-stopped`); with rootless Podman, enable a user service that does it
(for example `systemctl --user enable podman-restart.service`, or the
[Podman Quadlet](advanced-deployment.md#podman-quadlet-systemd-unit-for-the-container)
units) and check it with one test reboot. To restart everything with
podman-compose, use `podman compose down` and then `podman compose up -d` (the
volumes stay): with Podman 5.7 and podman-compose 1.5 on Ubuntu 26.04,
`podman compose restart` can leave Caddy stopped while it reports success, and
`down` can print `rootless netns: kill network process: permission denied`
(Ubuntu's AppArmor profile for `pasta` refuses Podman's stop signal) although
it removes the containers.

On the VM, in the directory that holds the generated files:

```bash
docker compose up -d --build      # or: podman compose up -d --build
docker compose ps
docker compose logs -f
```

If you use the Rullst database, run the migrations once, as their own step,
before sending traffic (see the note on migrations above):

```bash
docker compose run --rm app /app/<binary-name> db:migrate
```

(`<binary-name>` is your package name from `Cargo.toml`. The runtime image has
no shell, so call the binary directly.)

**Compression.** Static files come from the image already compressed
(Brotli or Zstandard, whichever the browser accepts), and Caddy passes them on
unchanged, with their caching: content-hashed names stay `immutable`. Pages
and other responses from the application are compressed by Caddy
(`encode zstd gzip`: Zstandard, or gzip for browsers without it). A compressed
page that shows text from the request (a search term, for example) next to a
secret can let an attacker who watches response sizes guess that secret (the
BREACH attack). Every Rullst page with a form carries the CSRF token, but
since 13.0.0-alpha.6 it is masked with a fresh random value in every
response, so it never repeats and compression does not reveal it. The
masking covers the CSRF token only: do not show other secrets (API keys,
reset or invitation tokens) in a page that also shows text from the request,
or exclude that route from compression with a path matcher
([compressed pages and BREACH](security-layers.md#compressed-pages-and-breach)).
Until 13.0.0-alpha.6 the generated `Caddyfile` had no `encode` directive and
sent pages uncompressed for this reason; `cargo rullst upgrade` reports an
older `Caddyfile` (`V13-DEPLOY-CADDY-ENCODE`).

When the DNS record is correct and ports 80 and 443 are open, Caddy requests
a certificate as soon as it starts, and retries until it gets one. Open
`https://your-domain.example` in a browser. If it does not work, read
`docker compose logs caddy`: the usual causes are a wrong DNS record, a closed
port, or a typo in the domain.

## 7. Logs

The application writes its logs to standard output, and the container engine
stores them:

```bash
docker compose logs --tail 200 app
docker compose logs -f caddy
```

The app's first line says where it listens. Because `Rullst.toml` trusts a
proxy, it also names the two proxy setups. This deployment is the second one:
Caddy runs in its own container and reaches the app over the compose network,
so the app keeps listening on `0.0.0.0` (the `HOST` that `compose.yaml` sets),
and only Caddy publishes ports on the VM. Set `HOST=127.0.0.1` only when the
proxy runs directly on the host, outside a container network; that includes an
app container that shares the host network (`--network host` or a Quadlet
`Network=host`).

On the host, `journalctl` shows the engine's own messages
(`sudo journalctl -u docker`). The default log driver can fill the disk on a
small VM, so limit it: in Docker, set `"log-driver": "local"` (or a
`max-size` and `max-file` option) in `/etc/docker/daemon.json` and restart
Docker. Podman has `--log-opt max-size=...` for the same purpose.

## 8. Back up the database volume

A backup that has never been restored is only a hope. Do both steps once.

**Built-in automatic SQLite backup (`13.1+`).** Rullst applications with the
`orm` feature (and `storage-s3` for cloud destinations) can capture consistent
online snapshots via SQLite's `VACUUM INTO`, upload them with SHA-256 metadata
and bounded retention to local disk, AWS S3, Cloudflare R2, or Bunny Edge
Storage, and restore them with `PRAGMA integrity_check`:

- **Scheduled online backups:** configure `rullst::db::backup::SqliteBackupManager`
  and attach it to [`Scheduler`](crates/core.md) with
  `manager.schedule_on(scheduler, "0 3 * * *")?` (or construct from environment
  with `SqliteBackupManager::from_project_dir(".")`, reading
  `RULLST_BACKUP_DRIVER` = `local` | `s3` | `r2` | `bunny`, `RULLST_BACKUP_*`,
  and failing closed in staging/production when cloud credentials are empty or
  `mock_*`). `VACUUM INTO` reads the database in one read transaction: in WAL
  mode the application keeps writing meanwhile; in rollback-journal mode its
  writes wait until the copy ends (and fail with "database is locked" if that
  takes longer than their busy timeout).
- **Artisan CLI commands in the runtime binary:** trigger an immediate online
  snapshot or an offline integrity-checked restore directly from the compiled
  binary (no external `sqlite3` CLI required inside the container):

```bash
docker compose exec app /app/<binary-name> db:backup

docker compose stop app
docker compose run --rm app /app/<binary-name> db:restore --latest --force
docker compose start app
```

**Size.** Snapshots are streamed: a backup writes its `VACUUM INTO` copy to
local disk, then hashes it and uploads it in 64 KiB buffers, and a restore
downloads into a temporary file beside the database the same way, so memory
use does not grow with the database. The size limit is **64 MiB** by default;
raise it with `RULLST_BACKUP_MAX_MIB` (or `with_max_backup_bytes`) to the size
of your database. It has no ceiling of its own (13.1.0-rc.1 allowed at most
256 MiB), so a large upload only starts after someone raised the limit on
purpose. A backup checks the database's pages in use against the limit before
it writes the copy, and the copy itself before it uploads it; a restore checks
the snapshot's recorded size before it downloads anything. S3 and R2 take an
object above 5 GiB only in parts: with the `storage-multipart` feature such a
snapshot is uploaded in equal parts of at least 64 MiB (at most 10,000),
without it the backup fails before uploading. Bunny Storage takes any size in
one request. Each streamed request has a deadline of one second per MiB it
moves, at least 120 seconds (the cloud client's own deadline when it is
longer), which assumes at least 1 MiB/s to the provider.

**Disk space.** Each run stages its copy in a new directory (mode `0700` on
Unix) under the system temporary directory or `with_staging_dir`, which needs
room for one full copy of the database, and removes it when it ends. With the
`local` driver the stored snapshot is a second copy, written to a temporary
file in the backup directory and renamed into place. A restore needs room
beside the database for the snapshot, plus a copy of the replaced database and
its `-wal`, `-shm` and `-journal` files unless you pass `--no-previous-backup`. On Unix and Windows each of these is
checked against the space available before it is written, and a shortfall
fails with "not enough disk space" before anything is written there; the check
cannot reserve the space, so another process can still fill the disk
meanwhile. On a small `/tmp` (often a memory-backed `tmpfs`), point
`with_staging_dir` at a directory on a larger disk.

**What a failed or cancelled run leaves.** A snapshot object is written whole
before its metadata (`<key>.meta.json`) and before the index lists it. A
backup that fails or is cancelled during the upload leaves no snapshot a
restore accepts: the local driver removes its temporary file and never renames
it into place, an S3 or R2 request whose body was not sent in full stores
nothing, an upload in parts is aborted (a bucket lifecycle rule for incomplete
multipart uploads, `AbortIncompleteMultipartUpload`, removes any parts an abort
could not, such as after a shutdown during the upload), and no metadata is
written for an upload that did not complete. One that
fails or is cancelled after the upload and before the metadata can leave a
complete snapshot without metadata: the index does not list it, and a restore
refuses it unless given its checksum (`--sha256`) or told not to require one
(`with_require_checksum(false)`). A restore that fails or is cancelled before the
final rename removes its temporary file and leaves the database as it was.

**One prefix per application and environment.** Snapshots, their checksums and
`index.json` live under `RULLST_BACKUP_PREFIX` (default `backups/sqlite`).
With local storage the snapshots get the permissions of any new file, also when
the database itself is private: on a machine with other users, run `chmod 700` on
the backup directory.
Give each application and each environment its own prefix, and let one
process write it: two writers on one prefix prune each other's snapshots, and
`db:restore --latest` can install the other one's database. The index lists
the newest 14 snapshots by default (`RULLST_BACKUP_RETENTION`, 1 to 256) and
deletes older ones; without retention (the `with_retention_count(None)` API)
nothing is deleted and the index lists the newest 256.

**What a restore checks and keeps.** `db:restore` refuses to replace a
database that another process holds open (an application in WAL mode, or any
connection inside a transaction) and changes nothing. An application that has
opened an empty file, and has files beside it, is noticed as well, except on a
file system without hard links (FAT, for example); so is one that writes to an
unreadable database while the restore copies it. An idle connection in
rollback-journal mode holds no lock and cannot be seen, so a restore over a
database in that mode (or over an empty file) also refuses, before anything is
downloaded, until you stop the application and say so with `--app-stopped`
(`SqliteRestoreOptions::with_application_stopped`). Stop the application
first in every case, as above, and start it only after the command has ended:
one that opens the database while the files are being replaced can keep the old
content, and the command does not notice it. Unless you pass `--no-previous-backup`, it first
writes a copy of the database it replaces, with every committed transaction
(those still in `-wal` included), to a new file
`<database>.pre-restore-<UTC time>-<id>.bak`; earlier copies are never
overwritten, so delete them yourself once you no longer need them. A file
SQLite cannot read (not a database, or damaged) is copied unchanged instead,
with its `-wal`, `-shm` and `-journal` files beside the copy, and the command
says so. If that copy fails, the restore stops, removes what it copied and
leaves the original files, `-wal` included, as they were.

With `--no-previous-backup` there is no such copy, and less protects a damaged
database when the restore fails after its checks. The files stay as they were
when the database has no valid SQLite header, or is empty with a `-wal`,
`-shm` or `-journal` beside it. A database whose header is intact and whose
later pages are damaged is not recognised without the copy: SQLite closes it
like a healthy one, which merges its `-wal` into it and deletes the `-wal`.
Copy the files yourself first if you may still want to repair it.

The copy gets its `.bak` name only once it is complete: a `….bak.partial`
file (with or without a `-journal`), or a `….bak-wal` without its `.bak`, was
left by a killed restore and can be deleted. So was a
`.rullst-restore-<id>.tmp`. Never delete a `.rullst-restore-<id>.old-wal`,
`.old-shm` or `.old-journal` before you have looked at it: it holds a sidecar
file of an earlier database. An empty directory with the database's name is
left by a restore killed while it set such files aside; the next restore says
so and names it, and `rmdir <path>` removes it. The restored file
keeps the permissions of the file it replaces. If the database path is a
symbolic link (a release directory that links to a shared one, for example),
the database it leads to is replaced, the link stays, and the copy is beside
that database.

**Journal mode and how the file is replaced.** `VACUUM INTO` writes its copy
in rollback-journal mode, so each backup records the source's journal mode in
its metadata and a restore puts a WAL database back in WAL mode (a backup made
by 13.1.0-rc.1, or a restore with `--sha256`, takes the mode of the database
it replaces). The snapshot is downloaded into a temporary file in the
database's directory and checksummed as it arrives, synced, checked with
`PRAGMA integrity_check`, and renamed over the database in one step. The replaced database's `-wal`, `-shm`
and `-journal` files are set aside first and deleted only once the new file is
in place (the directory is synced before and after the rename), so an old
`-wal` is never applied to the restored database; if the rename fails they are
put back and the replaced database is left as it was. When no database
existed, the restore never replaces one that appears during the download (an
application that started meanwhile): it fails with "already exists" and leaves
that file and its `-wal` alone. If `-wal`, `-shm` or `-journal` files of an
earlier database were left at that path, the restore holds the database's name
with an empty directory while it sets them aside, so no application can create
a database there at that moment. If one appears right after, the restore fails
and the message names the `.rullst-restore-<id>.old-*` files it kept: putting
them beside the new database would damage it. Checksums and file writes run off the async runtime threads.
If the restore process is killed between setting the files aside and the
rename, the replaced database's files remain as
`.rullst-restore-<id>.old-wal` (`-shm`, `-journal`) beside it: if the database
was not replaced, rename them back to `<database>-wal` and so on before
starting the application; otherwise delete them. If an empty directory has the
database's name, delete it too (`rmdir`). A leftover
`.rullst-restore-<id>.tmp` is an unfinished restore and can be deleted.

In development, a cloud driver without credentials uses an in-process offline
mock: `db:backup` then says that nothing was stored. S3, R2, and Bunny Edge
Storage uploads, metadata checks, and deletions are verified in CI against
deterministic offline mocks and loopback HTTP protocol fixtures (no live cloud
account).

**Manual SQLite container fallback.** Projects generated since 13.0.0-alpha.6 run SQLite in WAL mode
(`sqlite_journal_mode = "wal"` in `Rullst.toml`), so the volume holds
`rullst.db-wal` and `rullst.db-shm` next to `rullst.db` while the app runs,
and recent transactions can be only in `rullst.db-wal`. Copying `rullst.db`
alone is therefore not a backup. Use SQLite's own backup command, which reads
through the WAL and gives a consistent copy while the app is running (the
runtime image has no shell, so run it from a helper container that mounts the
same volume, or from the host path of the volume):

```bash
docker run --rm -v <volume-name>:/data -v "$PWD":/backup docker.io/library/alpine:3 \
  sh -c 'apk add --no-cache sqlite >/dev/null && sqlite3 /data/rullst.db ".backup /backup/rullst-$(date +%F).db"'
```

The volume is named after the directory that holds `compose.yaml`: for
`~/app` it is `app_app_data` (`docker volume ls` lists them; with Podman use
`podman run` and `podman volume ls`). `rullst.db` is the file the generated
`Dockerfile` names in `DATABASE_URL`; use yours if you changed it. `sqlite3
/data/rullst.db "VACUUM INTO '/backup/rullst.db'"` is an alternative that also
compacts the copy. A volume snapshot is a backup only if it captures the three
files at the same instant.

To **restore** a backup you made, stop the app, restore into the database
with the same helper, and start the app again:

```bash
docker compose stop app
docker run --rm -v <volume-name>:/data -v "$PWD":/backup docker.io/library/alpine:3 \
  sh -c 'apk add --no-cache sqlite >/dev/null && sqlite3 /data/rullst.db ".restore /backup/rullst-2026-01-31.db"'
docker compose start app
```

`.restore` replaces the content through SQLite, so a leftover `-wal` file
cannot be applied to the restored database (which could happen if you copied
a backup over `rullst.db` and kept the old `-wal`). The helper runs as root,
and SQLite gives files it creates to the database's owner (UID 10001). Restore
only backups you made yourself (see the
[SQLite advisory exception](security-advisory-exceptions.md)).

**Network storage.** WAL needs every process that opens the database on one
host and the volume on that host's disk, because they share an index in
memory. Keep the database on a local volume as `compose.yaml` does. If you
move it to a network filesystem (NFS, SMB/CIFS, Azure Files and similar
mounts), set `sqlite_journal_mode = "delete"` under `[database]` in
`Rullst.toml` first: the rollback journal works there (as well as SQLite does
on such filesystems), and the app switches the database back when it starts.

**PostgreSQL or MySQL.** Use `pg_dump` or `mysqldump` (or your managed
database's snapshots) on a schedule.

Then copy the backup off the VM (to object storage or another machine) with a
scheduled job such as `cron`, and every few months restore one into a
temporary copy of the app to prove it works. Provider "snapshots" of the whole
VM are a useful extra, but they are not a substitute for a database-level
backup. Check each provider's current pricing for snapshots and backups.

## 9. Update and roll back with image tags

Never deploy the image called `latest`: you could not say afterwards what is
running. Give every build a tag you can read, such as the date or the Git
commit:

```bash
docker build -t my-app:$(git rev-parse --short HEAD) .
```

Make the `app` service in `compose.yaml` use that tag (add an `image:` line under `app:`, as in step 4B, or change it), then:

```bash
docker compose run --rm app /app/<binary-name> db:migrate   # only if there are new migrations
docker compose up -d app
curl -fsS https://your-domain.example/ready
```

To **roll back**, change the `image:` line back to the previous tag and run
`docker compose up -d app` again. Keep the last few images on the VM
(`docker image ls`) and do not run `docker image prune -a` before you are sure
the new version is fine. A rollback does not undo a database migration: write
migrations so the previous version still works with the new schema, and take a
backup (section 8) before any change that removes or rewrites data.

Caddy keeps serving while the app container is replaced: the generated
`Caddyfile` holds each request for up to 15 seconds while the app is down and
checks `/health` every 5 seconds, so a quick restart shows as slower responses
rather than errors. A single VM still cannot replace the app without any gap;
if you need zero downtime, you need more than one machine, which is outside
this guide ([Kubernetes](advanced-deployment.md#kubernetes) is one option).

## 10. Keep the VM healthy

- Apply operating-system security updates regularly
  (`sudo apt update && sudo apt upgrade`); consider unattended upgrades.
- Keep SSH key-only and, if you wish, install `fail2ban`.
- Watch disk space (`df -h`) and memory (`free -h`).
- Keep the VM's firewall at 22, 80 and 443. Do not publish database ports.

## What CI checks

Rullst's CI runs this guide's main path (`.github/check-vm-deploy.py`) on a
GitHub-hosted Ubuntu runner, for the Blank and SaaS starters, with Docker and
with rootless Podman (`podman compose` with podman-compose):

- `cargo rullst new`, then `cargo rullst deploy`, then the copy of step 4A and
  a `.env.production` with `RULLST_ENV` and `APP_KEY` (SaaS adds its billing
  settings), checked with `cargo rullst deploy:doctor`;
- `compose up -d --build` with `DOMAIN=localhost`, so Caddy uses its own local
  certificate authority instead of Let's Encrypt;
- `/health` over HTTPS through Caddy, the HTTP-to-HTTPS redirect, a page
  compressed with Zstandard and with gzip whose CSRF token is masked
  differently in two responses, the htmx client served from the image's
  `.br` and `.zst`
  files (Blank: its content-hashed name stays `immutable`), Server-Sent
  Events that arrive one by one through `encode zstd gzip` with each
  `Accept-Encoding` (Blank, from a `RealtimeSse` route the check adds to
  the project; the starters serve no event stream), that only
  Caddy publishes ports, Caddy's fixed address, and in both containers a
  read-only root filesystem, no capabilities except Caddy's
  `NET_BIND_SERVICE`, and `no-new-privileges`;
- `compose run --rm app /app/<binary-name> db:migrate`, a page that reads the
  database (SaaS: registering an account, with a Secure session cookie), and
  the same after a restart (`docker compose restart`; Podman recreates the
  containers with `down` and `up -d`), with the SQLite file still in its
  volume;
- that the database is in WAL mode with its `-wal` file in the volume, owned
  by UID 10001, the SQLite backup command of section 8 while the app runs,
  the restore of section 8 with the app stopped (the account still signs in
  afterwards), and no panic in the logs.

It does not cover a real domain, DNS or Let's Encrypt, a provider account or
firewall, an Arm machine, a reboot, path 4B, or PostgreSQL and MySQL.

## Where next

- Providers: [Hetzner Cloud](deploy-hetzner.md),
  [DigitalOcean](deploy-digitalocean.md),
  [Oracle Cloud](deploy-oracle-cloud.md), [Google Cloud](deploy-google-cloud.md).
- Other ways to run the same image: [Advanced deployment](advanced-deployment.md).
- Before real users: the [production monitoring](production-monitoring.md) and
  [security architecture](security-architecture.md) pages.
