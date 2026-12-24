//! Review rules for 13.1 changes that an application may need to look at
//! although its code still builds: the SQLite advisory exception that 13.1
//! no longer needs, the queue worker and shutdown code that 13.0 printed or
//! taught, and the behaviour of `rullst-ai`, `rullst-mail`, `rullst-studio`
//! and `rullst-nexus` that changed without `[app] behavior`, and three
//! limits of generated code that an earlier CLI wrote differently (the
//! credential limit without a share per IPv6 /48, the codes of `make:mfa`
//! and the password-reset cooldown). They are listed after the rules of `catalog.rs` in `CATALOG`.

use super::{FindingKind::Review, Rule};

/// The row both SQLite advisory rules belong to.
const SQLITE_ADVISORY_ROW: &str = "SQLite advisory exception removed";

pub(crate) const AUDIT_IGNORE_SQLITE_ADVISORY: Rule = Rule {
    code: "V13-AUDIT-IGNORE-SQLITE-ADVISORY",
    kind: Review,
    introduced: "13.1.0",
    row: SQLITE_ADVISORY_ROW,
    message: "this line still ignores `RUSTSEC-2026-0459` (SQLite before 3.54, bundled by `libsqlite3-sys` before 0.39), as the CI workflow of an earlier `cargo rullst new` does; since 13.1.0 Rullst requires `sqlx` 0.9.1, which accepts the fixed `libsqlite3-sys`, so the exception is not needed once `Cargo.lock` holds 0.39 or later",
    guidance: "Run `cargo update -p libsqlite3-sys` (Cargo keeps the version the lock file names until then; `V13-LIBSQLITE3-SYS-UPDATE` reports an older one), check that `cargo audit` passes without the exception, then remove `--ignore RUSTSEC-2026-0459` from the step, or the advisory's entry from `deny.toml` or `.cargo/audit.toml`. The CI workflow that `cargo rullst new` writes since 13.1.0 runs `cargo audit` with no ignore. A line kept on purpose can carry `rullst-upgrade: reviewed V13-AUDIT-IGNORE-SQLITE-ADVISORY`.",
};

pub(crate) const LIBSQLITE3_SYS_UPDATE: Rule = Rule {
    code: "V13-LIBSQLITE3-SYS-UPDATE",
    kind: Review,
    introduced: "13.1.0",
    row: SQLITE_ADVISORY_ROW,
    message: "`Cargo.lock` holds `libsqlite3-sys` below 0.39, or a manifest requires a version that admits none from 0.39 on; its bundled SQLite (before 3.54) is affected by `RUSTSEC-2026-0459`, and although Rullst 13.1 accepts the fixed release, Cargo keeps the version the lock file names",
    guidance: "After the upgrade, run `cargo update -p libsqlite3-sys` (Rullst's own lock files use 0.40.0, which bundles SQLite 3.54.1), and change a requirement of your own that stops below 0.39, such as `libsqlite3-sys = \"0.37\"`, to one that admits it (`\"0.40\"`). Then remove the `--ignore RUSTSEC-2026-0459` of the project's CI (`V13-AUDIT-IGNORE-SQLITE-ADVISORY`).",
};

pub(crate) const WORKER_HANDLE_DROPPED: Rule = Rule {
    code: "V13-WORKER-HANDLE-DROPPED",
    kind: Review,
    introduced: "13.1.0",
    row: "Queue worker shutdown",
    message: "this code binds a queue worker's handle to `_` or to an underscore name, as the 13.0 `make:worker` printed (`let _worker_handle = workers::start_workers(worker)?;`), so the worker is aborted when the binding is dropped (at the end of `main`, or at once for `_`) and a job in flight stays `processing` until its lease stalls (600 seconds by default; the fifth stall fails it); or it passes on a worker's `shutdown().await` result with `?`, which makes a normal stop exit with an error after any earlier job failure",
    guidance: "Keep the handle (`let worker_handle = workers::start_workers(worker)?;`) and, after `Server::run` returns, stop it and log what it reports instead of using `?`: `if let Err(error) = worker_handle.shutdown().await { tracing::warn!(%error, \"queue worker reported an error before it stopped\"); }`, as `make:worker` prints since 13.1.0. A job in flight then goes back to the queue at once. `shutdown` returns the first worker error not yet read with `next_error()`, a job that failed hours earlier included. A handle kept and stopped elsewhere on purpose can carry `rullst-upgrade: reviewed V13-WORKER-HANDLE-DROPPED`.",
};

pub(crate) const SHUTDOWN_CTRL_C_ONLY: Rule = Rule {
    code: "V13-SHUTDOWN-CTRL-C-ONLY",
    kind: Review,
    introduced: "13.1.0",
    row: "Graceful shutdown signals",
    message: "this `run_with_shutdown` call is in a file that waits for `ctrl_c()` and names neither `shutdown_signal` nor a `SIGTERM` handler (`SignalKind::terminate`); a shutdown future that waits only for Ctrl+C, as tutorial 34 showed in 13.0, replaces the `SIGTERM` handling of `Server::run`, so `docker stop`, Kubernetes and systemd end the process without draining it",
    guidance: "Wait for `rullst::server::builder::shutdown_signal().await` (Ctrl+C and, on Unix, `SIGTERM`, the signals `Server::run` drains on) in the shutdown future instead of `tokio::signal::ctrl_c()`, then run your own steps, such as `RealtimeSse::shutdown()`. A future that receives `SIGTERM` another way can carry `rullst-upgrade: reviewed V13-SHUTDOWN-CTRL-C-ONLY`.",
};

pub(crate) const AI_GUARDRAIL_IMAGES: Rule = Rule {
    code: "V13-AI-GUARDRAIL-IMAGES",
    kind: Review,
    introduced: "13.1.0",
    row: "AI guardrail images",
    message: "this file uses the `rullst-ai` client, guardrail or providers; since 13.1.0 the guardrail (every `AiClient` call, the built-in providers, RAG context selection and the reply check of `StatefulChat`) also refuses raw HTML `img`, `image`, `source`, `input`, `video` and `audio` tags whose source is not certainly local (`data:` URLs included), and a Markdown image followed in its paragraph by text that could make it point at a remote destination (`[![logo](logo.png)](https://…)`, `vec![x] (https://…)`), anywhere in the text, code included, with `AiError::BlockedByFirewall(\"data_exfiltration\")`",
    guidance: "Two kinds of text can now be refused. New text: a retrieved web page, a relayed HTML e-mail, a prompt that quotes a remote image. Stored text: a conversation the application sends again, because an ordinary earlier reply with an HTML example, a badge or `vec![x]` beside a link is refused each time it is sent, and then every later turn fails. `StatefulChat` of `rullst-ai` needs no change: it replaces such an entry in the request by a placeholder. A service generated by `make:chat-session` before 13.1.0-rc.2, or your own code that sends stored messages, must do the same: add each stored message with `builder.message(Message::assistant(text).stored())` and check the new text with `AiGuardrails::prepare` before saving it; a refused stored `system` message stays an error, so rewrite it or send it from code (code in the migration guide, under Stored conversations). The HTML inspection has no setting to turn it off: strip or rewrite those tags before the call, put Rust code such as `vec![x]` in a code span or its own paragraph, and handle `BlockedByFirewall(\"data_exfiltration\")`. Reported once per file, at the first line that names one of these types; mark that line `rullst-upgrade: reviewed V13-AI-GUARDRAIL-IMAGES` once checked.",
};

pub(crate) const AI_TRUNCATED_REPLIES: Rule = Rule {
    code: "V13-AI-TRUNCATED-REPLIES",
    kind: Review,
    introduced: "13.1.0",
    row: "AI truncated replies",
    message: "since 13.1.0 `OpenAiCompatibleProvider` (the DeepSeek and Ollama presets, and Groq or a custom `OPENAI_BASE_URL` in `AiClient::auto()`) returns `AiError::ApiError` (`… reply is incomplete …`) for a reply that is not streamed and stopped at the output token limit or that a content filter withheld, where 13.0 returned the partial text",
    guidance: "Set an output limit the replies fit in with `OpenAiCompatibleProvider::with_max_tokens` (without it no limit is sent and the server's default applies), or handle the error. To keep a reply cut at the token limit, opt in with `with_truncated_replies()` and read it from `chat_with_usage`, whose `ChatCompletion::is_truncated()` marks it; the plain-text methods and streams still fail. Reported once per file, at the first line; mark it `rullst-upgrade: reviewed V13-AI-TRUNCATED-REPLIES` once checked.",
};

pub(crate) const MAIL_MOCK_CHECKS: Rule = Rule {
    code: "V13-MAIL-MOCK-CHECKS",
    kind: Review,
    introduced: "13.1.0",
    row: "SMTP and SES mocks",
    message: "this code or setting selects Mail's SMTP or SES driver; since 13.1.0 the SMTP mock (an empty or `mock_*` host, or a `mock_*` user or password) and the SES fixture run the checks of live delivery before recording a message, so a message without a sender or a body, one scheduled for later or (SES) one with an address that is not 7-bit returns `MailError::ConfigError` or `ValidationError` where 13.0 returned `Ok(())`",
    guidance: "Real delivery is unchanged. Tests and development flows that send through these mocks now get the error production would return: set `MAIL_FROM` (or `[mail] from`) or the message's `from`, give it a body, and do not schedule it through the mock. Reported once per Rust file and at each driver setting of a `.env` file or `Rullst.toml`; mark a checked location `rullst-upgrade: reviewed V13-MAIL-MOCK-CHECKS`.",
};

pub(crate) const LOCAL_ACCESS_ERRORS: Rule = Rule {
    code: "V13-LOCAL-ACCESS-ERRORS",
    kind: Review,
    introduced: "13.1.0",
    row: "Studio and Nexus local access errors",
    message: "this code names `LocalAccessRequiresDebugBuild` in a file that does not name `LocalAccessRequiresDevelopmentEnvironment`; since 13.1.0 building the local Studio boundary (`LocalStudioAccess::protect_router`) or a loopback Nexus policy in a debug build whose environment is staging, production or invalid, or whose `.env` or `Rullst.toml` cannot be read, fails with `StudioBuildError::LocalAccessRequiresDevelopmentEnvironment` or `NexusBuildError::LocalAccessRequiresDevelopmentEnvironment`, and `LocalAccessRequiresDebugBuild` means a release build only",
    guidance: "Where start-up code matches `LocalAccessRequiresDebugBuild` to start without Studio or Nexus and returns every other error, match `LocalAccessRequiresDevelopmentEnvironment` the same way, or a debug build deployed to staging or production stops at start-up. This is not behind `[app] behavior`.",
};

pub(crate) const CREDENTIAL_NETWORK_LIMIT: Rule = Rule {
    code: "V13-CREDENTIAL-NETWORK-LIMIT",
    kind: Review,
    introduced: "13.1.0",
    row: "Generated credential limit per IPv6 /48",
    message: "this `credential_rate_limit` was generated by an earlier CLI, which budgets credential submissions per IPv4 address or IPv6 /64 only, so the /64s of one IPv6 allocation each get the full budget; the 13.1 CLI generates a share for each IPv6 /48 as well",
    guidance: "A controller of the 13.1 CLI takes an attempt from the client's budget and then one from the share of its IPv6 /48 (`NETWORK_CREDENTIAL_ATTEMPTS_PER_MINUTE`, 120 as generated), and answers `429` beyond either. Take `NETWORK_CREDENTIAL_ATTEMPTS_PER_MINUTE`, the `NETWORK_CREDENTIAL_LIMITER` and `REFUSED` limiters, `credential_rate_limit`, `admits_credentials` and `network_key` from the `src/controllers/auth_controller.rs` of a project made with that CLI (the SaaS starter of `cargo rullst new`); routes stay as they are. The budgets are kept in each application process, and behind a reverse proxy they see client addresses only with `[security] trusted_proxies`. A controller that limits submissions another way can carry `rullst-upgrade: reviewed V13-CREDENTIAL-NETWORK-LIMIT`.",
};

pub(crate) const MFA_ATTEMPT_LIMIT: Rule = Rule {
    code: "V13-MFA-ATTEMPT-LIMIT",
    kind: Review,
    introduced: "13.1.0",
    row: "Generated second sign-in step",
    message: "security: this second sign-in step of `make:mfa` was generated by an earlier CLI: its limit of five codes in five minutes is not exact when requests for one account arrive in parallel on PostgreSQL, the form that turns the factor off has no limit for each account, and a password change does not end a sign-in that waits for its code",
    guidance: "The 13.1 CLI generates a corrected one; nothing changes it in an existing project. Follow the item \"Two-step verification of `make:mfa`\" of the migration guide (https://rullst.github.io/Rullst/book/migration-v13.html#code-the-130-cli-generated): one migration that adds a column, `src/controllers/mfa/challenge.rs`, `factor.rs` and `account.rs` from a new project, and the calls in `src/controllers/mfa.rs` and the sign-in handlers. An application that keeps its own version of the file on purpose can mark the line `rullst-upgrade: reviewed V13-MFA-ATTEMPT-LIMIT`.",
};

pub(crate) const MFA_STEP_UP_SHARE: Rule = Rule {
    code: "V13-MFA-STEP-UP-SHARE",
    kind: Review,
    introduced: "13.1.0",
    row: "Generated second sign-in step",
    message: "security: this second sign-in step of `make:mfa` was generated by the CLI of 13.1.0-rc.2: codes sent from a session (to turn the factor off, or in your own `verify_step_up` checks) can use up the account's five codes, and its owner then waits up to five minutes to sign in",
    guidance: "The 13.1.0 CLI lets sessions use two of the five codes only. Replace `src/controllers/mfa/challenge.rs` with the one of a project made with that CLI (`cargo rullst auth`, then `cargo rullst make:mfa`), or change yours by hand as the migration guide shows (https://rullst.github.io/Rullst/book/migration-v13.html#code-the-130-cli-generated), which also has two small changes in other files; no table changes. An application that keeps its own version of the file on purpose can mark the line `rullst-upgrade: reviewed V13-MFA-STEP-UP-SHARE`.",
};

pub(crate) const PASSWORD_RESET_COOLDOWN: Rule = Rule {
    code: "V13-PASSWORD-RESET-COOLDOWN",
    kind: Review,
    introduced: "13.1.0",
    row: "Generated password-reset cooldown",
    message: "this password-reset model was generated by an earlier CLI: on MySQL and MariaDB, parallel requests for one account can each issue a token within the 60-second cooldown, so several reset emails are sent and only the last link works",
    guidance: "Copy `issue` from the `src/models/password_reset.rs` of a project made with the 13.1 CLI (`cargo rullst auth` or the SaaS starter); no other file and no table changes. See the migration guide (https://rullst.github.io/Rullst/book/migration-v13.html#code-the-130-cli-generated). A version of your own can carry `rullst-upgrade: reviewed V13-PASSWORD-RESET-COOLDOWN`.",
};
