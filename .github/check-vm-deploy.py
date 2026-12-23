#!/usr/bin/env python3
"""Start the files `cargo rullst deploy` writes, on a real engine (Linux CI only).

Installs the CLI from the packaged archives; for the Blank and SaaS starters,
runs `cargo rullst deploy`, copies the project as docs/src/vm-deployment.md
(step 4A) does, builds the generated Dockerfile and starts compose.yaml and the
Caddyfile with Docker or rootless Podman. Checks /health over HTTPS through
Caddy (its local CA), the HTTP redirect, the unpublished app port, the
hardening, compressed pages whose CSRF token is masked per response,
pre-compressed static files, Server-Sent Events streamed through the
Caddyfile's `encode` (Blank), a migrated SQLite database (SaaS: an account) in
its volume across `compose restart`, in WAL mode, backed up while the app runs
and restored while it is stopped (section 8), and the logs. The generated deployment files are never
modified: the unpublished release crates enter the build context as packaged
archives through `[patch.crates-io]`, as in .github/test-packaged-distribution.sh,
and the Blank project gets one route the starters lack, an event stream.
"""

from __future__ import annotations

import argparse
import contextlib
import hashlib
import json
import os
from pathlib import Path
import secrets
import shutil
import socket
import sqlite3
import subprocess
import sys
import tarfile
import tempfile
import time
import tomllib

from vm_deploy_http import (EVENTS, Failure, check_application, check_compression, check_event_stream,
                            check_https, expect, log)

ROOT = Path(__file__).resolve().parent.parent
STARTERS = ("blank", "saas")
CADDY_ADDRESS = "172.31.250.10"
# Already pulled by compose.yaml; used read-only to list the data volume.
CADDY_IMAGE = "docker.io/library/caddy:2-alpine"
# The helper image of the guide's SQLite backup and restore (section 8).
ALPINE_IMAGE = "docker.io/library/alpine:3"
NET_BIND_SERVICE = 1 << 10
GENERATED = ("Dockerfile", ".dockerignore", "compose.yaml", "Caddyfile")
CLI_PACKAGES = ("cargo-rullst",)
PATCH_DIRECTORY = "rullst-ci-packages"
DATABASE_SUFFIXES = (".db", ".sqlite", ".sqlite3")
TIMINGS: list[tuple[str, float]] = []
MANIFEST = "Cargo.toml"
# The Blank router's last line, after which add_event_stream mounts its route.
ROUTER_ANCHOR = ".merge_axum(rullst::health::health_router())"
EVENT_STREAM = """
// Added by .github/check-vm-deploy.py, not by the CLI: a Server-Sent Events
// stream with an event every 500 ms, which the check reads through the
// generated Caddyfile's `encode` (the starters serve no event stream).
mod deploy_smoke_events {
    use rullst::realtime::{BroadcastManager, RealtimeSse, RealtimeSseConfig};
    use rullst::web::axum::response::Response;
    use std::sync::{Arc, OnceLock};
    use std::time::Duration;

    static STREAM: OnceLock<(Arc<BroadcastManager>, RealtimeSse)> = OnceLock::new();

    pub async fn events() -> Response {
        let (channels, sse) = STREAM.get_or_init(|| {
            let channels = Arc::new(BroadcastManager::new());
            let ticker = Arc::clone(&channels);
            rullst::runtime::spawn(async move {
                let mut tick: u64 = 0;
                loop {
                    rullst::runtime::time::sleep(Duration::from_millis(500)).await;
                    tick += 1;
                    let _ = ticker.publish("deploy-smoke", "tick", &format!("tick {tick}"));
                }
            });
            (channels, RealtimeSse::new(RealtimeSseConfig::new()))
        });
        sse.channel(channels, "deploy-smoke")
    }
}
"""


@contextlib.contextmanager
def step(title: str):
    """Collapses a step's output in the Actions log and records its duration."""
    log(f"::group::{title}")
    started = time.monotonic()
    try:
        yield
    finally:
        TIMINGS.append((title, time.monotonic() - started))
        log("::endgroup::")


def run(command: list[str], *, cwd: Path | None = None, env: dict[str, str] | None = None,
        timeout: int = 600, capture: bool = False, check: bool = True,
        quiet: bool = False) -> subprocess.CompletedProcess:
    if not quiet:
        log("$ " + " ".join(command))
    result = subprocess.run(
        command, cwd=cwd, env=env, timeout=timeout, text=True,
        stdout=subprocess.PIPE if capture else None,
        stderr=subprocess.STDOUT if capture else None,
    )
    if check and result.returncode != 0:
        if capture:
            log(result.stdout)
        raise Failure(f"`{' '.join(command[:3])}` exited with {result.returncode}")
    return result


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


class Engine:
    """`docker` or rootless `podman`, with the compose command the guide uses."""

    def __init__(self, name: str):
        self.name = name
        self.project = ""
        self.env = dict(os.environ)
        if name == "docker":
            self.env["BUILDKIT_PROGRESS"] = "plain"
        else:
            # Debian and Ubuntu: `apt install podman podman-compose` (VM guide).
            self.env["PODMAN_COMPOSE_PROVIDER"] = "podman-compose"

    def __call__(self, *args: str, **options) -> subprocess.CompletedProcess:
        return run([self.name, *args], env=self.env, **options)

    def output(self, *args: str, **options) -> str:
        return self(*args, capture=True, **options).stdout.strip()

    def compose(self, project: Path, *args: str, **options) -> subprocess.CompletedProcess:
        return run([self.name, "compose", *args], cwd=project, env=self.env, **options)

    def inspect(self, container: str) -> dict:
        return json.loads(self.output("inspect", container, quiet=True))[0]

    def containers(self, service: str | None = None) -> list[str]:
        filters = ["--filter", f"label=com.docker.compose.project={self.project}"]
        if service:
            filters += ["--filter", f"label=com.docker.compose.service={service}"]
        return self.output("ps", "-aq", *filters, quiet=True).split()


def extract_archives(packages: Path, version: str, work: Path) -> tuple[Path, list[str]]:
    order = json.loads((ROOT / ".github/release-order.json").read_text())
    extracted = work / "packages"
    extracted.mkdir(parents=True)
    for crate in order:
        archive = packages / f"{crate}-{version}.crate"
        if not archive.is_file():
            raise Failure(f"missing package archive {archive}")
        with tarfile.open(archive) as handle:
            handle.extractall(extracted, filter="data")
    return extracted, [crate for crate in order if crate not in CLI_PACKAGES]


def patch_section(paths: dict[str, str]) -> str:
    lines = ["", "# Added by .github/check-vm-deploy.py: the release crates are not on",
             "# crates.io before publication, so these packaged archives replace them.",
             "[patch.crates-io]"]
    lines += [f'"{crate}" = {{ path = {json.dumps(path)} }}' for crate, path in paths.items()]
    return "\n".join(lines) + "\n"


def install_cli(extracted: Path, crates: list[str], version: str, work: Path) -> dict[str, str]:
    """`cargo install` from the archive, as users get it; it writes registry pins."""
    package = extracted / f"cargo-rullst-{version}"
    manifest = package / MANIFEST
    paths = {crate: str(extracted / f"{crate}-{version}") for crate in crates}
    manifest.write_text(manifest.read_text() + patch_section(paths))
    root = work / "install"
    run(["cargo", "install", "--path", str(package), "--root", str(root), "--offline",
         "--locked", "--debug", "--force"], timeout=45 * 60)
    env = dict(os.environ)
    env["PATH"] = f"{root / 'bin'}{os.pathsep}{env['PATH']}"
    env["RULLST_DISABLE_UPDATE_CHECK"] = "true"
    run(["cargo", "rullst", "--version"], env=env)
    return env


def create_project(starter: str, env: dict[str, str], version: str,
                   work: Path) -> tuple[Path, dict[str, str]]:
    projects = work / "projects"
    projects.mkdir(exist_ok=True)
    name = f"deploy-{starter}"
    run(["cargo", "rullst", "new", name, "--default", "--blueprint", starter,
         "--skip-initial-migration"], cwd=projects, env=env, timeout=300)
    project = projects / name
    dependencies = tomllib.loads((project / MANIFEST).read_text())["dependencies"]
    expect(not any(isinstance(spec, dict) and "path" in spec for spec in dependencies.values()),
           "the generated manifest uses registry dependencies only")
    expected_requirement = f"={version}" if "-" in version else version
    expect(dependencies["rullst"]["version"] == expected_requirement,
           f"the generated manifest uses rullst {expected_requirement}")

    deploy = run(["cargo", "rullst", "deploy"], cwd=project, env=env, capture=True, timeout=120)
    log(deploy.stdout)
    for file in GENERATED:
        expect((project / file).is_file(), f"`cargo rullst deploy` wrote {file}")
    config = tomllib.loads((project / "Rullst.toml").read_text())
    expect(config.get("security", {}).get("trusted_proxies") == [CADDY_ADDRESS],
           "Rullst.toml trusts only the generated Caddy address")
    return project, {file: sha256(project / file) for file in GENERATED}


def patch_release_crates(project: Path, extracted: Path, crates: list[str], version: str) -> None:
    """The harness change to every project: archives inside the build context."""
    target = project / PATCH_DIRECTORY
    target.mkdir()
    paths = {}
    for crate in crates:
        shutil.copytree(extracted / f"{crate}-{version}", target / f"{crate}-{version}")
        paths[crate] = f"{PATCH_DIRECTORY}/{crate}-{version}"
    manifest = project / MANIFEST
    manifest.write_text(manifest.read_text() + patch_section(paths))
    # The Dockerfile builds with --locked: "Generate and commit Cargo.lock".
    run(["cargo", "generate-lockfile"], cwd=project, timeout=600)


def add_event_stream(project: Path) -> None:
    """Mounts EVENT_STREAM at EVENTS on the router in the Blank project's
    src/main.rs (`--default` generates no hot-reload src/lib.rs); no
    deployment file changes."""
    main_rs = project / "src" / "main.rs"
    source = main_rs.read_text()
    expect(source.count(ROUTER_ANCHOR) == 1, f"the Blank router ends with `{ROUTER_ANCHOR}` once")
    route = (f'{ROUTER_ANCHOR}\n    .merge_axum(rullst::web::axum::Router::new()'
             f'.route("{EVENTS}", rullst::web::axum::routing::get(deploy_smoke_events::events)))')
    main_rs.write_text(source.replace(ROUTER_ANCHOR, route) + EVENT_STREAM)
    log(f"added the event stream route {EVENTS} to src/main.rs")


def production_settings(starter: str) -> str:
    """The minimal `.env.production` of the guide; SaaS adds its billing settings."""
    # RULLST_ENV is also set by the image; `deploy:doctor` checks it in this file.
    settings = {"RULLST_ENV": "production", "APP_KEY": secrets.token_hex(32)}
    if starter == "saas":
        # Production refuses mock billing; Stripe is never contacted here.
        settings.update({
            "BILLING_API_KEY": "sk_test_rullst_ci_placeholder",
            "BILLING_WEBHOOK_SECRET": "whsec_" + secrets.token_hex(24),
            "BILLING_REDIRECT_URL": "https://localhost/dashboard",
            "BILLING_ALLOWED_PLAN_IDS": "price_starter,price_pro",
            "RULLST_PUBLIC_ORIGIN": "https://localhost",
        })
    return "".join(f"{key}={value}\n" for key, value in settings.items())


def copy_to_vm(project: Path, starter: str, work: Path) -> Path:
    """`rsync -av --exclude target --exclude .git --exclude '.env*' ./ vm:~/app/`."""
    vm = work / "vm" / project.name
    shutil.copytree(project, vm, ignore=shutil.ignore_patterns("target", ".git", ".env*"))
    (vm / ".env").write_text("DOMAIN=localhost\n")
    production = vm / ".env.production"
    production.write_text(production_settings(starter))
    production.chmod(0o600)
    return vm


def proc_status(pid: int) -> dict[str, str]:
    lines = Path(f"/proc/{pid}/status").read_text().splitlines()
    return {key: value.strip() for key, _, value in (line.partition(":") for line in lines)}


def app_stopped(state: dict, first_start: bool) -> str | None:
    """Why the app container is not running, if it stopped or crash-loops."""
    # A crash loop shows as policy restarts; `compose restart` itself may count
    # as one on some engines, so only the first start checks restarts.
    status = state["State"].get("Status")
    restarted = first_start and (state.get("RestartCount") or state["State"].get("Restarting"))
    if status in ("exited", "dead") or restarted:
        return (f"state {status}, exit {state['State'].get('ExitCode')}, "
                f"restarts {state.get('RestartCount')}")
    return None


def caddy_health(engine: Engine, caddy: str) -> str | None:
    state = engine.inspect(caddy)["State"]
    if state.get("Status") != "running":
        return state.get("Status")
    return (state.get("Health") or state.get("Healthcheck") or {}).get("Status")


def wait_until_healthy(engine: Engine, first_start: bool, deadline: float = 300) -> tuple[str, str]:
    """Waits for the Caddy health check (it probes the app's /health)."""
    started = time.monotonic()
    while time.monotonic() - started < deadline:
        app, caddy = engine.containers("app"), engine.containers("caddy")
        if len(app) == 1 and len(caddy) == 1:
            stopped = app_stopped(engine.inspect(app[0]), first_start)
            if stopped:
                raise Failure(f"the app container stopped ({stopped})")
            if caddy_health(engine, caddy[0]) == "healthy":
                log(f"ok: compose reports Caddy healthy after {time.monotonic() - started:.0f}s")
                return app[0], caddy[0]
            # Rootless Podman runs health checks from systemd user timers; when
            # the runner has none, run the generated check explicitly.
            if (engine.name == "podman" and time.monotonic() - started > 90
                    and engine("healthcheck", "run", caddy[0], check=False).returncode == 0):
                log("ok: `podman healthcheck run` passed (no systemd timer ran it)")
                return app[0], caddy[0]
        time.sleep(5)
    raise Failure(f"Caddy did not report healthy within {deadline:.0f}s")


def check_hardening(engine: Engine, container: str, service: str, capabilities: int) -> dict:
    info = engine.inspect(container)
    host = info["HostConfig"]
    log(f"{service}: SecurityOpt={host.get('SecurityOpt')} CapDrop={host.get('CapDrop')} "
        f"CapAdd={host.get('CapAdd')} Tmpfs={host.get('Tmpfs')}")
    expect(host.get("ReadonlyRootfs") is True, f"{service} has a read-only root filesystem")
    expect(not host.get("Privileged"), f"{service} is not privileged")
    # The container's tmpfs mount point, inspected, never written by this script.
    expect("/tmp" in (host.get("Tmpfs") or {}), f"{service} has a tmpfs on /tmp")  # NOSONAR
    status = proc_status(int(info["State"]["Pid"]))
    expect(status.get("NoNewPrivs") == "1", f"{service} runs with no-new-privileges")
    for field in ("CapEff", "CapPrm", "CapBnd"):
        expect(int(status[field], 16) == capabilities,
               f"{service} {field} is {capabilities:#x} (cap_drop ALL"
               + (", cap_add NET_BIND_SERVICE)" if capabilities else ")"))
    return info


def check_ports(app: dict, caddy: dict) -> None:
    for name, info in (("app", app), ("caddy", caddy)):
        log(f"{name}: PortBindings={info['HostConfig'].get('PortBindings')} "
            f"Ports={info['NetworkSettings'].get('Ports')}")
    expect(not any((app["HostConfig"].get("PortBindings") or {}).values())
           and not any((app["NetworkSettings"].get("Ports") or {}).values()),
           "the app port is not published on the host")
    with socket.socket() as probe:
        probe.settimeout(3)
        expect(probe.connect_ex(("127.0.0.1", 3000)) != 0, "nothing answers on host port 3000")
    published = set(caddy["HostConfig"].get("PortBindings") or {})
    expect({"80/tcp", "443/tcp", "443/udp"} <= published, "Caddy publishes 80, 443 and 443/udp")
    addresses = [network.get("IPAddress") for network in caddy["NetworkSettings"]["Networks"].values()]
    expect(CADDY_ADDRESS in addresses, f"Caddy holds the trusted proxy address {CADDY_ADDRESS}")
    expect(app["Config"].get("User") == "10001:10001", "the app runs as 10001:10001")


def caddy_root(engine: Engine, caddy: str, work: Path) -> Path:
    ca = work / f"{engine.project}-caddy-root.crt"
    for _ in range(30):
        if engine("cp", f"{caddy}:/data/caddy/pki/authorities/local/root.crt", str(ca),
                  check=False).returncode == 0:
            return ca
        time.sleep(2)
    raise Failure("Caddy's local CA certificate never appeared")


def check_database(engine: Engine, project: Path, app: dict, binary: str, command: str) -> str:
    output = engine.compose(project, "run", "--rm", "app", f"/app/{binary}", command,
                            capture=True, timeout=300).stdout
    log(output)
    if command == "db:status":
        expect("Applied" in output and "Pending" not in output,
               "the migrations applied before the restart are still recorded")
    volume = next(mount["Name"] for mount in app["Mounts"] if mount.get("Destination") == "/app/data")
    listing = engine.output("run", "--rm", "-v", f"{volume}:/data:ro", "--entrypoint", "ls",
                            CADDY_IMAGE, "-ln", "/data")
    log(listing)
    databases = [line.split() for line in listing.splitlines()
                 if line.startswith("-") and line.endswith(DATABASE_SUFFIXES)]
    expect(any(fields[2] == "10001" and int(fields[4]) > 0 for fields in databases),
           f"the SQLite database is a non-empty file owned by 10001 in volume {volume}")
    return volume


def sqlite_helper(engine: Engine, volume: str, backup: Path, commands: str) -> list[str]:
    """Runs `commands` in the guide's helper container (section 8): Alpine with
    the sqlite3 shell, the data volume at /data and `backup` at /backup. Its
    output (with the engine's pull messages) is followed by `ls -ln /data`."""
    script = f"apk add --no-cache sqlite >/dev/null && {commands} && ls -ln /data"
    output = engine.output("run", "--rm", "-v", f"{volume}:/data", "-v", f"{backup}:/backup",
                           ALPINE_IMAGE, "sh", "-c", script, timeout=300)
    log(output)
    return output.splitlines()


def owned_by_the_app(listing: list[str]) -> dict[str, str]:
    """The owner of each `rullst.db*` file in an `ls -ln` listing, which must be
    the app's user although the helper runs as root."""
    owners = {fields[-1]: fields[2] for fields in (line.split() for line in listing)
              if len(fields) > 2 and fields[0].startswith("-") and fields[-1].startswith("rullst.db")}
    log(f"database files and owners: {owners}")
    expect(owners.get("rullst.db") == "10001" and set(owners.values()) == {"10001"},
           "rullst.db and its -wal/-shm files are owned by 10001")
    return owners


def check_backup(engine: Engine, volume: str, work: Path, account: bool) -> Path:
    """The live database is in WAL mode (the generated Rullst.toml), with its
    -wal file in the volume; the guide's backup command (section 8) copies it
    while the app runs, including what is still only in the -wal file (SaaS:
    the session row of the sign-in just made), and the copy is opened."""
    backup = work / f"{engine.project}-backup"
    backup.mkdir()
    output = sqlite_helper(engine, volume, backup,
                           'echo "journal_mode=$(sqlite3 /data/rullst.db "PRAGMA journal_mode")" '
                           '&& sqlite3 /data/rullst.db ".backup /backup/rullst-$(date +%F).db"')
    modes = [line.split("=", 1)[1] for line in output if line.startswith("journal_mode=")]
    expect(modes == ["wal"], f"the app's database is in WAL mode ({modes})")
    expect("rullst.db-wal" in owned_by_the_app(output), "the -wal file is next to rullst.db")
    copies = list(backup.glob("rullst-*.db"))
    expect(len(copies) == 1, "the backup command wrote one database copy")
    # immutable: the copy may record WAL mode; it is read without a -wal file.
    with sqlite3.connect(f"file:{copies[0]}?mode=ro&immutable=1", uri=True) as database:
        users = database.execute("SELECT COUNT(*) FROM users").fetchone()[0]
        sessions = (database.execute("SELECT COUNT(*) FROM rullst_auth_sessions").fetchone()[0]
                    if account else 0)
    expect(users == (1 if account else 0), f"the backup holds the users table ({users} rows)")
    expect(sessions == (2 if account else 0),
           f"the backup holds both sign-ins' sessions, the latest from the -wal file ({sessions})")
    return copies[0]


def check_restore(engine: Engine, vm: Path, volume: str, copy: Path) -> None:
    """The guide's restore (section 8): the app stopped, `.restore` from the
    copy with the helper, the app started again."""
    if engine.name == "docker":
        engine.compose(vm, "stop", "app", timeout=300)
    else:
        # podman-compose's service commands are unreliable on rootless runners
        # (see `restart`); stop the container itself.
        for container in engine.containers("app"):
            engine("stop", container, timeout=300)
    output = sqlite_helper(engine, volume, copy.parent,
                           f'sqlite3 /data/rullst.db ".restore /backup/{copy.name}"')
    owned_by_the_app(output)
    if engine.name == "docker":
        engine.compose(vm, "start", "app", timeout=300)
    else:
        for container in engine.containers("app"):
            engine("start", container, timeout=300)


def check_logs(engine: Engine) -> None:
    for container in engine.containers():
        logs = engine.output("logs", container, quiet=True)
        expect("panicked" not in logs, f"container {container[:12]} logged no panic")
        if container in engine.containers("app"):
            log("\n".join(logs.splitlines()[:25]))
        else:
            expect("Caddyfile input is not formatted" not in logs, "Caddy accepts the Caddyfile as formatted")


def diagnostics(engine: Engine) -> None:
    log("::group::Container diagnostics")
    engine("ps", "-a", "--filter", f"label=com.docker.compose.project={engine.project}", check=False)
    for container in engine.containers():
        engine("inspect", "--format", "{{.Name}} {{.State.Status}} exit={{.State.ExitCode}} "
               "restarts={{.RestartCount}}", container, check=False)
        engine("logs", "--tail", "200", container, check=False)
    log("::endgroup::")


def restart(engine: Engine, vm: Path) -> None:
    """`docker compose restart`. With podman-compose, `restart` exits 0 while it
    can leave Caddy stopped ("container state improper", or "rootless netns:
    kill network process: permission denied": Ubuntu 26.04's AppArmor profile
    for pasta refuses podman's SIGTERM), so the Podman job recreates both
    containers with `down` and `up -d` instead; the volumes stay, which is the
    stronger persistence check."""
    if engine.name == "docker":
        engine.compose(vm, "restart", timeout=300)
        return
    result = engine.compose(vm, "down", capture=True, check=False, timeout=300)
    log(result.stdout)
    expect(not engine.containers(), "`podman compose down` removed the containers (volumes kept)")
    if "rootless netns" in result.stdout:
        log("::warning title=Rootless Podman::`podman compose down` could not stop the rootless "
            "network process; the containers were removed and start again below")
        denials = run(["sudo", "dmesg"], capture=True, check=False, quiet=True).stdout
        log("\n".join(line for line in denials.splitlines() if 'profile="pasta"' in line)[-3000:])
    engine.compose(vm, "up", "-d", timeout=600)


LOOPBACK_PORTS = """\
services:
  caddy:
    ports: !override
      - "127.0.0.1:80:80"
      - "127.0.0.1:443:443"
      - "127.0.0.1:443:443/udp"
"""


def port_listeners() -> list[tuple[str, str]]:
    """The host address and the `ss` line of each listener on ports 80 and 443."""
    lines = run(["sudo", "ss", "-Hlnptu", "sport = :80 or sport = :443"],
                capture=True, quiet=True, timeout=30).stdout.splitlines()
    return [(line.split()[4].rsplit(":", 1)[0], line) for line in lines if line.strip()]


def share_ports(vm: Path) -> None:
    """Some hosted runners run GitHub's `outbound-proxy` on 127.0.0.2:443 (seen
    since 21 December 2026), and nothing can listen on every address of a port
    that one address holds. There, and only there, an override file publishes
    Caddy on 127.0.0.1; the generated compose.yaml is used as it is. A listener
    on 127.0.0.1 or on every address fails the check with its name."""
    listeners = port_listeners()
    if not listeners:
        return
    found = "\n".join(line for _, line in listeners)
    log(f"Listeners on ports 80 and 443 before the start:\n{found}")
    others = all(address.startswith("127.") and address != "127.0.0.1" for address, _ in listeners)
    expect(others, "the runner leaves 127.0.0.1:80 and 127.0.0.1:443 free")
    (vm / "compose.override.yaml").write_text(LOOPBACK_PORTS)
    log("::notice title=Ports on 127.0.0.1 only::another program of this runner listens on port 80 "
        "or 443 of another loopback address; Caddy is published on 127.0.0.1 in this run")


def deploy(engine: Engine, starter: str, vm: Path, work: Path) -> None:
    binary = tomllib.loads((vm / MANIFEST).read_text())["package"]["name"]
    password = secrets.token_urlsafe(18)
    with step(f"{starter}: build the image and start compose.yaml with {engine.name}"):
        share_ports(vm)
        engine.compose(vm, "up", "-d", "--build", timeout=25 * 60)
    with step(f"{starter}: wait for the health check and check the deployment"):
        app_id, caddy_id = wait_until_healthy(engine, first_start=True)
        app = check_hardening(engine, app_id, "app", 0)
        caddy = check_hardening(engine, caddy_id, "caddy", NET_BIND_SERVICE)
        check_ports(app, caddy)
        ca = caddy_root(engine, caddy_id, work)
        check_https(ca)
    with step(f"{starter}: migrate once, restart, and check the database volume"):
        check_database(engine, vm, app, binary, "db:migrate")
        check_application(starter, ca, password, registered=False)
        check_compression(starter, ca)
        if starter == "blank":
            check_event_stream(ca)
        restart(engine, vm)
        app_id, _ = wait_until_healthy(engine, first_start=False)
        check_https(ca)
        volume = check_database(engine, vm, engine.inspect(app_id), binary, "db:status")
        check_application(starter, ca, password, registered=True)
        copy = check_backup(engine, volume, work, account=starter == "saas")
    with step(f"{starter}: restore the backup with the app stopped"):
        check_restore(engine, vm, volume, copy)
        wait_until_healthy(engine, first_start=False)
        check_https(ca)
        check_application(starter, ca, password, registered=True)
        check_logs(engine)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--engine", choices=("docker", "podman"), required=True)
    parser.add_argument("--packages", type=Path, default=ROOT / "target/package")
    parser.add_argument("--starter", choices=STARTERS, action="append")
    args = parser.parse_args()
    if os.environ.get("GITHUB_ACTIONS") != "true" and os.environ.get("RULLST_VM_DEPLOY_SMOKE") != "1":
        log("This check binds ports 80/443 and builds container images; it runs in CI "
            "(or set RULLST_VM_DEPLOY_SMOKE=1 on a disposable machine).")
        return 2
    version = tomllib.loads((ROOT / "cargo-rullst" / MANIFEST).read_text())["package"]["version"]
    # A private directory under the runner's temp dir, never a shared path.
    work = Path(tempfile.mkdtemp(prefix="rullst-vm-deploy-", dir=os.environ.get("RUNNER_TEMP")))
    engine = Engine(args.engine)
    run(["df", "-h", "/"])
    with step("Install the CLI from the packaged archives"):
        extracted, crates = extract_archives(args.packages.resolve(), version, work)
        env = install_cli(extracted, crates, version, work)

    for starter in args.starter or STARTERS:
        with step(f"{starter}: create the project and run `cargo rullst deploy`"):
            project, digests = create_project(starter, env, version, work)
            patch_release_crates(project, extracted, crates, version)
            if starter == "blank":
                add_event_stream(project)
            vm = copy_to_vm(project, starter, work)
            # The guide's offline check of the production settings file.
            run(["cargo", "rullst", "deploy:doctor", "--env-file", ".env.production"],
                cwd=vm, env=env, timeout=120)
        engine.project = vm.name
        failed = True
        try:
            deploy(engine, starter, vm, work)
            expect({file: sha256(vm / file) for file in GENERATED} == digests,
                   "the generated deployment files ran unmodified")
            failed = False
        finally:
            if failed:
                diagnostics(engine)
            engine.compose(vm, "down", "-v", check=False, timeout=300)
            run(["df", "-h", "/"], check=False)
        expect(not engine.containers(), "`compose down -v` removed every container")

    summary = [f"| {title} | {seconds / 60:.1f} min |" for title, seconds in TIMINGS]
    report = "\n".join([f"### Generated VM deployment ({engine.name})", "", "| Step | Time |",
                        "| :--- | ---: |", *summary, ""])
    log(report)
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as handle:
            handle.write(report + "\n")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (Failure, subprocess.TimeoutExpired) as error:
        log(f"::error title=Generated VM deployment::{error}")
        sys.exit(1)
