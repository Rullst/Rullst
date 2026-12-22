# Guarded local AI tools

`rullst-ai` includes a local tool registry, not provider-native function calling
or an autonomous agent runtime. Model-produced tool names and arguments are
untrusted input. The only execution entry point requires all of these controls:

- an exact registry-level allowlist (`ToolExecutionPolicy`);
- a principal-specific authorization set (`ToolExecutionContext`);
- a closed, bounded JSON object validated from `ToolParam` declarations;
- non-zero serialized input/output limits and a per-context call budget;
- a mandatory `ToolAuditSink` that fails execution closed when unavailable; and
- a one-use, exact-payload approval for `Destructive` and `Financial` tools.

The application authenticates the principal and approver. Rullst does not infer
authorization from model output, a prompt, a role string, or tool registration.

A call to an unregistered tool is denied with `ToolExecutionError::ToolNotFound`
and audited. When the requested name is not a 1-64 byte `[A-Za-z0-9_-]`
identifier, the denial and the error carry `invalid-tool-` plus the first 16 hex
digits of the name's SHA-256 digest instead, so every sink accepts the record
and the untrusted text is neither stored nor echoed.

## Minimal read-only dispatch

```rust
use rullst_ai::ai::{
    AiTool, InMemoryToolAuditTrail, ToolExecutionContext, ToolExecutionPolicy,
    ToolParam, ToolRegistry, ToolRisk,
};
use serde_json::{Value, json};

struct AccountStatus;

impl AiTool for AccountStatus {
    fn name(&self) -> &str { "account_status" }
    fn description(&self) -> &str { "Read an account status" }
    fn parameters(&self) -> Vec<ToolParam> {
        vec![ToolParam::new(
            "account_id",
            "string",
            "Authorized account identifier",
            true,
        )]
    }
    fn risk(&self) -> ToolRisk { ToolRisk::ReadOnly }
    fn execute(
        &self,
        payload: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        Ok(json!({ "account_id": payload["account_id"], "status": "active" }))
    }
}

let mut registry = ToolRegistry::new();
registry.register(AccountStatus)?;

let policy = ToolExecutionPolicy::new(["account_status"])?
    .with_payload_limits(4 * 1024, 16 * 1024)?;
let mut context = ToolExecutionContext::new(
    "authenticated-user-17",
    ["account_status"],
    3,
)?;
let audit = InMemoryToolAuditTrail::new(128)?;

let output = registry.execute(
    "account_status",
    json!({ "account_id": "acct-17" }),
    &mut context,
    &policy,
    &audit,
)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

`additionalProperties: false` is emitted in the exported schema and enforced at
dispatch. Supported parameter types are the bounded JSON primitives `string`,
`number`, `integer`, `boolean`, `object`, `array`, and `null`. Applications must
perform domain validation inside the tool as well: a JSON string is not proof
that an account identifier belongs to the principal.

## Destructive and financial approval

High-risk approval is bound to the exact serialized payload. Changing an amount,
destination, identifier, or any other field produces
`ToolExecutionError::ApprovalPayloadMismatch`.

The fragment below continues with the registry, context, policy, audit sink and
high-risk tool initialized by the application as described above, so it is
contextual rather than a standalone program:

```rust,ignore
use rullst_ai::ai::HumanApproval;
use serde_json::json;

let payload = json!({ "invoice_id": "inv-42", "amount_cents": 1500 });
let approval = HumanApproval::for_payload(
    "issue_refund",
    &payload,
    "authenticated-reviewer-9",
    "support ticket FIN-42",
)?;
context.approve(approval);

let result = registry.execute(
    "issue_refund",
    payload,
    &mut context,
    &policy,
    &audit,
)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

The approval is consumed once. Its approver and bounded reason are recorded in
authorized/success/failure audit events, while the payload itself is omitted to
avoid duplicating secrets or personal data in the audit trail.

`execute` is synchronous, and so is each record it makes: with
`DurableToolAuditTrail` each one waits for a file flush (calls that run at the
same time share one). From async code, run `execute` with
`tokio::task::spawn_blocking` so the flush and the tool do not hold a runtime
worker.

The sink is called before and after execution. If it rejects the `Authorized`
record, the tool does not run, a matching approval stays in the context for a
retry after the sink recovers, and the call returns
`ToolExecutionError::AuditUnavailable`. `DurableToolAuditTrail` keeps room
for the outcome when it records `Authorized` (one record, and as many bytes as
the `Authorized` record), and records other events only outside that room, so
a full record or byte quota refuses the call before the tool runs (since 13.1;
13.0 ran the tool and could not record its outcome). If a sink still rejects
the outcome record after the tool ran, for example after an I/O error or in an
application's own sink, the
call returns `ToolExecutionError::OutcomeUnaudited` with the unrecorded outcome
and discards the tool output. The side effect may have happened in that case:
make destructive and financial tools idempotent, or reconcile with the tool's
own records before approving the same operation again.

`execute` runs the tool synchronously on the caller's thread, so a tool must
bound its own I/O. Since 13.1 a tool that panics is recorded as `Failed` and
the call returns `ToolExecutionError::ExecutionFailed`; the panic no longer
unwinds through `execute`, which left the trail with an `Authorized` record
and no outcome. An application built with `panic = "abort"` still stops the
process.

## Durable local evidence

`InMemoryToolAuditTrail` is bounded and process-local; it is intended for local
development and tests. It refuses the events the durable trail refuses (an
empty or oversized principal, an invalid tool identifier, incomplete or
oversized approval evidence, or a missing risk outside a denial) with
`ToolExecutionError::AuditUnavailable`. A single-process service can instead
open the built-in bounded local trail:

```rust,no_run
use rullst_ai::ai::DurableToolAuditTrail;

let audit = DurableToolAuditTrail::try_open("storage/audit/ai-tools.log")?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

Each append is synchronized and followed by `sync_data`. The distinct
versioned tool stream has 16 MiB and 4,096-record default ceilings, validates
every frame and event on restart, and rejects corruption, unsafe file types,
external length changes and quota exhaustion. `try_open_with_max_bytes` may set
a smaller byte ceiling.

A crash or power loss during an append can leave an unfinished record at the
end of the file, and the trail then refuses to open (`CorruptRecord`). Since
13.1 `DurableToolAuditTrail::discard_torn_tail(path)`, called before
`try_open`, removes a beginning of one record, or zeros no longer than one
record, after the last complete one; `DurableRagAuditTrail` has the same
function. An intact last record that lost
only its newline gets the newline back. Anything else, such as a zeroed file,
foreign bytes or an earlier defect, is refused with `CorruptRecord`.
The process stopped before that append returned: a tool whose `Authorized`
record was cut short did not run, and one whose outcome record was cut short
may have. Opening does not repair by itself, because damage inside the last
record can look like a crash. The function returns what it did
(`DurableAuditRepair`: `NotNeeded`, `UnfinishedRemoved { bytes }` or
`NewlineRestored`): log the last two, and keep a copy of the file if you must
investigate.

A trail holds a shared file lock while it is open, and the repair needs it
alone, so a repair during a restart that overlaps the old process fails with
`InUse` instead of removing its records. On Windows the file's sharing mode does
this. A trail of 13.0 or 13.1.0-rc.1 takes no lock: outside Windows, stop those
processes before a repair. On a file system without file locks trails work as
before and the repair is refused.

This is a single-process local writer, not an external audit service. Its
SHA-256 frames detect accidental or same-length record corruption but are not a
signature or HMAC. The host owns trusted directory permissions, exclusive
writer operation, rotation, retention, backup, incident export and deletion
policy. Multi-instance applications should implement `ToolAuditSink` over an
appropriate durable destination.

## Production boundary

The registry deliberately does not provide network fetchers, shell execution,
database ownership policy, distributed budgets, provider tool-call parsing, or
human identity verification. Tools providing those capabilities must enforce
their own domain authorization and egress policies. The [provider capability
matrix](ai-provider-capabilities.md) therefore continues to report provider
tools as unsupported.
