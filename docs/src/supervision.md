# Transparent exam and parental supervision

**Status: v13 package, first published in the 13.0.0-alpha.1
prerelease.** The implemented contract and observation extension passed combined
source/archive acceptance in PR #239. The package is included in the release
inventory. It supplies no verified guardianship, device-wide
control or legal-compliance certification. Its
[maturity tier](maturity.md) is **Extension** (since 13.0.0-alpha.5): it was
exercised on a real phone in the 13.0.0-alpha.5 acceptance application
(camera presence, a covered camera, page hidden and visible, loudness
statistics from the microphone and parental time windows). Supported does not
mean suitable for every purpose: read Responsible use first.

## Responsible use

`rullst-supervision` is designed for **consented, transparent** supervision:
online exams and assessments, and parental controls over a learning
application. Read this section before you integrate it.

- **The person supervised knows and agrees.** Collection starts only after the
  learner acknowledges the exact policy and notice versions and the selected
  collection categories. The session state stays visible, and the learner can
  pause or end collection. Re-enabling a removed category needs a new session
  and a new acknowledgement.
- **Only typed observations.** The store accepts the selected categories as
  typed events: page visibility, window focus, clipboard occurrences (never
  contents), fullscreen changes, capture status and optional camera-presence or
  audio-activity findings. Camera and audio findings come only from adapters
  your application supplies, for sessions whose acknowledged collection
  includes them. The crate captures no media itself and accepts no arbitrary
  payloads.
- **No covert mode.** There is no hidden or silent capture mode, and the project
  will not add one. A request for covert collection is out of scope.
- **Not for general surveillance.** The crate is not designed for security
  cameras, CCTV, workplace monitoring or watching people who have not been
  told. Observations are incomplete and forgeable; they never prove
  misconduct, identity or attendance, and they must not trigger automatic
  penalties.
- **You are responsible for the law.** Operators must comply with the law where
  they and the people supervised are, including data-protection and
  children's-privacy rules. Take particular care with minors: confirm who may
  consent for them and verify guardian relationships independently. The crate
  provides no legal-compliance certification.

## Package and integration boundary

The separate crate has optional `exam`, `parental`, `sqlite` and `analysis` features. The
SQLite adapter selects both domain modules; neither the crate nor storage becomes
a Core/default dependency. Its first backend uses a concrete adapter generic
over a trusted server clock, with real SQLite and deterministic clocks in tests.
Applications integrate it directly. v13 removed the generated full-LMS consumer
(`make:supervision`) together with the complete Academy scaffold it targeted.

The host authenticates the actor and checks current school membership, course
access and administrative authority. Store context constructors validate opaque
identifiers; they do not authenticate a browser or prove a family relationship.
Host membership checks and supervision state are separate transaction boundaries.
They must run on every request; do not reuse a browser's tenant/role claim.

## Scoped authority

A trusted operator can install an expiring grant for one tenant, learner,
resource, delegate and action after independently verifying the relationship.
Provisioning includes a bounded opaque evidence reference; no identity documents
or raw verification evidence are stored. `ExamReview` and `ParentalManage` are
distinct. A parental manager cannot read exam observations through that grant.
Generic teacher roles, age results, matching email names and checkboxes confer
no such authority. No public self-provisioning route is planned.

Every delegate operation checks the current grant in its SQLite transaction.
Completed grant revocation blocks subsequent operations, including reads. It
cannot recall an already committed response. Revoking a parental manager does
not remove the learner's content restrictions; only the operator can remove
management explicitly. A persistent global revision counter prevents stale
forms from matching a recreated grant or policy after bounded cleanup.

## Visible exam sessions

The learner explicitly starts collection for a server-selected resource and
acknowledges exact policy/notice versions and the selected collection categories. Session IDs are random. The learner
can pause, resume with fresh acknowledgement or end collection. End is terminal;
every transition uses the displayed revision, and lifetime is at most eight
hours. Starting also compares the last retained session revision atomically;
a form from before a pause/end cannot silently start a new session. Application
forms should expire well before the minimum session retention, as the removed
generated forms did. Session access is tenant/subject bound; existing
course/assessment access must still be checked by the application.

Visibility remains the default. Explicit selection also supports browser focus,
clipboard occurrence and fullscreen events, capture status and optional adapter
findings. Each observation binds a session,
its current revision and the exact next client sequence. Unknown, repeated,
out-of-order, paused, ended, expired and over-budget submissions are rejected.
Receipt time comes from the server; event rate and stored counts are bounded.
Events do not extend lifetime. They are incomplete, forgeable reports and never
establish cheating, attendance, attention, identity or time spent learning.
No event changes grades, answers, enrollment or penalties.

The crate captures no camera, microphone or screen media, and collects no key
logging, clipboard content, browsing history, location, fingerprint or arbitrary
payload; camera and audio findings come only from the host's adapters. The
consumer must show active/paused/ended state and stop sending after pause/end.
No-JavaScript controls must still work without claiming visibility observations.

## Observation extension

The September 20 extension keeps the implementation in `rullst-supervision`.
There is no separate `rullst-proctoring` crate. It adds exact collection selection,
typed browser/capture observations and bounded camera-presence/audio-activity
adapter orchestration. The [integration guide](supervision-observations.md) covers
the APIs, source attribution, cancellation, schema transition and test boundaries.

A browser consumer observes only selected events on its own page. It cannot
enumerate every open window/application or recognize outside answers. The host
owns media capture permission, a local or remote model, accessibility alternatives
and human review; the framework includes no detector or automatic penalty.

## Parental application restrictions

An operator enrolls a learner and a server-selected access-policy resource into
parental management. Enrolled learners are denied while no valid policy exists.
An explicitly authorized manager can set a bounded course allowlist and one
absolute UTC access window, using the current revision. The window
(`CoursePolicy::new(courses, not_before, expires_at)`) is a single period of
at most 30 days, not a recurring schedule. Daily allowed hours, such as
16:00–18:00 on school days, belong to the host: it keeps the schedule and
replaces the window each day with `set_course_policy` and the current
revision. Missing/expired policy,
clock failure and storage failure deny protected operations. Unmanaged learners
retain the existing learning authorization. These restrictions cannot grant
enrollment, unpublished lessons or assessment permissions.

The host integration must enforce policy on the original lesson-play and
progress paths. A new dashboard alone is insufficient. Existing independently
authorized cross-subject administrator corrections remain administrative work,
not learner access. They retain role, actor/subject membership and original
course checks; they confer no reviewer or parental-manager authority. The learner can inspect
the applicable window/policy. Already delivered content cannot be recalled.
There is no operating-system control, recurring timezone schedule or daily
screen-time accounting in this increment.

## SQLite, clocks and retention

Use one private local database with explicit exclusive initialization, verified
schema/configuration, WAL/full synchronization, bounded pool/lock waits and
parameterized SQL. `open` never creates or repairs missing state. The deployment
epoch must match the independently retained configuration. A trusted-directory
assumption is required; the adapter is not a sandbox for hostile filesystem
administrators or network filesystems.

`BEGIN IMMEDIATE` serializes state changes and clock/revision advancement.
Since 13.1.0, operations that only read (`authority`, `parental`,
`learning_access`, `latest_exam`, `session`, `events` and `observations`) read
one consistent snapshot of committed state in a deferred transaction instead,
with the same configuration, clock and capacity checks, so they neither queue
for the store's one write lock nor wait for each other. Within the stored
second a read takes no lock and commits nothing. The first read in a later
second records that second as the clock's high-water mark in the same
transaction, which SQLite allows only when no change was committed after its
snapshot; otherwise the read waits for the writer, records the second and
reads again (at most three snapshots, then `SupervisionError::Conflict`), so a
result never predates a change recorded at an earlier second. Check time
after waits and before returning an authorized result.
Clock rollback, malformed records, capacity exhaustion and uncertain commits
fail closed. A failed or cancelled mutation can have an uncertain outcome;
reload state before retrying, and never infer success from a timeout.

Event retention is explicit, from one hour to seven days. Reads exclude expired
events immediately; bounded operator cleanup removes eligible rows. Session
metadata has bounded retention after its maximum lifetime. Grants and managed
learners have separate hard capacities; active management is never evicted.
Capacities are store-wide. An ended session keeps its slot until its retention
(start, policy lifetime and event retention) ends, so one learner (tenant and
subject) may retain at most 64 sessions, or the store-wide limit when lower;
`Limits::subject_sessions` selects another bound that every opener must share.
Events stay until their own retention ends, even after the session ends, so one
learner may also hold at most 4096 unexpired events across all sessions, or the
store-wide event limit when lower; a further observation returns `Capacity`.
`Limits::subject_events` selects another event bound that every opener must share.
When a store-wide session or event limit is reached, admission first removes a
bounded batch of rows already past retention in any tenant, so logically
deleted state never blocks new work. Since 13.1.0 the grant limit works the
same way: a new grant at the limit first removes a bounded batch of grants
that already expired, in any tenant, so one tenant's expired grants never
refuse another tenant's `provision_authority` (before, only the owning
tenant's `purge_expired` removed them). An expired grant authorizes nothing,
and `authority` then returns `None` for it instead of the expired record.
Schedule `purge_expired` for each tenant all the same, so that removal does
not depend on the store filling up. Hosts should still rate-limit starts.
Readers that overlap without a pause can keep SQLite's automatic checkpoints
from resetting the write-ahead log, which then grows with the writes until
one does. The store caps what a reset log keeps at 4 MiB (`PRAGMA
journal_size_limit`), and `purge_expired` ends with a best-effort `PRAGMA
wal_checkpoint(TRUNCATE)`, which empties the log once no read still uses an
older snapshot. Between purges, while reads keep overlapping, the log cannot
reset and grows with the write rate: at about 700 writes a second it reached
about 60 MB in a minute. On a busy store, run `purge_expired` every few
seconds to once a minute; a store with pauses in its traffic resets the log
on its own.
SQL deletion does not erase copies in WAL, free pages or backups. Operators own
file permissions, encryption, keys, backups and retention beyond these records.
Restoring a stale database with its old epoch can restore revoked authority:
quiesce the feature and re-establish authority/policies with a new epoch before
resuming. No automatic rollback or failover claim is made.

## Acceptance before package admission

- Real database reopen and new-process operation, two independent pools, exact
  revision races, expiry during lock waits, cancellation, corruption, capacity,
  clock rollback and bounded retention/purge.
- Cross-school/learner/delegate negatives; expired/revoked grants; no role-only
  authority, no parental-to-exam privilege escalation and no stale-form replay.
- Real generated LMS authentication, CSRF, operator provisioning, session
  transitions and original learning-route enforcement; existing access denial
  remains effective for unmanaged and managed learners.
- Actual browser exercise with visible controls, keyboard/no-JS behavior,
  minimal event payloads and no capture or background reports after stop.
- Full workspace, strict Clippy, formatting, feature/panic boundaries and an
  installed-archive consumer before registry inclusion. Phase completion means
  the named behavior and tests exist; no mock-only package admission.

The generated LMS consumer supplied the application and browser evidence above
before v13 removed it. Applications that integrate the crate directly need their
own equivalent acceptance.

## Application integration

v13 no longer generates a supervision consumer: `make:supervision` targeted the
complete Academy LMS, which v13 removed (the smaller LMS is now the
`examples/lms` application, without supervision). Integrate the crate directly. The host application authenticates the actor, checks membership
and authority, provisions operators out of band and wires the SSR controls and
retention workers to the contracts above. Existing stores are never upgraded or
enabled by default. The removed generator remains in the git history as a
reference implementation.
