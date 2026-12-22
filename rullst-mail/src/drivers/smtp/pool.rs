//! The connections one `SmtpDriver` keeps open between messages.

use super::connection::{Endpoint, Failure, answers, close, deliver};
use super::{SmtpDriver, SmtpReuse};
use crate::error::MailError;
use lettre::address::Envelope;
use lettre::transport::smtp::client::AsyncSmtpConnection;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Instant;
use tokio::runtime::{Handle, Id as RuntimeId};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task::AbortHandle;

pub(super) struct SmtpPool {
    shared: Arc<Shared>,
}

// `SmtpDriver` had these before it had a pool. A panicking send drops its
// connection and permit and leaves the idle list whole, so they hold.
impl std::panic::UnwindSafe for SmtpPool {}
impl std::panic::RefUnwindSafe for SmtpPool {}

struct Shared {
    limits: SmtpReuse,
    /// One permit per connection that is opening, sending or closing.
    busy: Arc<Semaphore>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// Where the idle connections go; replaced when the driver's host, port
    /// or credentials change.
    endpoint: Option<Arc<Endpoint>>,
    idle: Vec<Idle>,
    next_id: u64,
}

/// An open connection that carries no message.
struct Idle {
    id: u64,
    /// The runtime whose I/O driver the socket belongs to.
    runtime: RuntimeId,
    since: Instant,
    messages: u32,
    connection: AsyncSmtpConnection,
    /// Closes the connection when its idle time is over.
    timer: AbortHandle,
}

impl SmtpPool {
    pub(super) fn new(limits: SmtpReuse) -> Self {
        Self {
            shared: Arc::new(Shared {
                limits,
                busy: Arc::new(Semaphore::new(limits.max_connections as usize)),
                state: Mutex::default(),
            }),
        }
    }

    /// Sends one message over an idle connection or a new one.
    ///
    /// The connection is owned by this future until the relay accepted the
    /// message, so a failed or cancelled send never puts one back. Only a
    /// message whose content was not sent yet is tried a second time, once,
    /// and only after an idle connection turned out to be over.
    pub(super) async fn send(
        &self,
        driver: &SmtpDriver,
        envelope: &Envelope,
        email: &[u8],
        opened: &AtomicU64,
    ) -> Result<(), MailError> {
        let shared = &self.shared;
        let permit = Arc::clone(&shared.busy)
            .acquire_owned()
            .await
            .map_err(|_| MailError::transport("smtp", "SMTP connections are closed"))?;
        let endpoint = shared.endpoint(driver)?;
        let open = async || {
            opened.fetch_add(1, Ordering::Relaxed);
            endpoint.open().await
        };

        if let Some((mut connection, messages)) = shared.take_idle().await {
            match deliver(&mut connection, envelope, email).await {
                Err(Failure::SessionEnded(_)) => {
                    drop(connection);
                    // The other idle connections likely ended with it.
                    shared.forget_idle();
                }
                outcome => {
                    return shared.finish(outcome, connection, messages, permit).await;
                }
            }
        }
        let mut connection = open().await?;
        let outcome = deliver(&mut connection, envelope, email).await;
        shared.finish(outcome, connection, 0, permit).await
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        // No statement under this lock can leave the list half-changed.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The endpoint of the driver's current settings. Idle connections of
    /// earlier settings are closed.
    fn endpoint(&self, driver: &SmtpDriver) -> Result<Arc<Endpoint>, MailError> {
        let mut state = self.state();
        if let Some(endpoint) = &state.endpoint
            && endpoint.serves(driver)
        {
            return Ok(Arc::clone(endpoint));
        }
        state.forget_idle();
        let endpoint = Arc::new(Endpoint::of(driver)?);
        state.endpoint = Some(Arc::clone(&endpoint));
        Ok(endpoint)
    }

    /// The most recently used idle connection the relay still answers on. One
    /// that fails the check takes the other idle ones with it, so a relay
    /// that went away costs one check and not one per connection.
    async fn take_idle(&self) -> Option<(AsyncSmtpConnection, u32)> {
        let idle = self.pop_idle(Handle::current().id())?;
        let (mut connection, messages) = (idle.connection, idle.messages);
        if answers(&mut connection).await {
            return Some((connection, messages));
        }
        self.forget_idle();
        None
    }

    /// Takes an idle connection of `runtime`. Without one, idle connections
    /// of other runtimes make room for the connection about to be opened.
    fn pop_idle(&self, runtime: RuntimeId) -> Option<Idle> {
        let mut state = self.state();
        let expired = |idle: &Idle| idle.since.elapsed() >= self.limits.idle_timeout;
        state.retain(|idle| !expired(idle));
        if let Some(index) = state.idle.iter().rposition(|idle| idle.runtime == runtime) {
            let idle = state.idle.remove(index);
            idle.timer.abort();
            return Some(idle);
        }
        let maximum = self.limits.max_connections as usize;
        let busy = maximum.saturating_sub(self.busy.available_permits());
        let mut surplus = (state.idle.len() + busy).saturating_sub(maximum);
        state.retain(|_| {
            let keep = surplus == 0;
            surplus = surplus.saturating_sub(1);
            keep
        });
        None
    }

    fn forget_idle(&self) {
        self.state().forget_idle();
    }

    /// Keeps the connection after an accepted message, and closes it
    /// otherwise. `messages` is what it carried before this one.
    async fn finish(
        self: &Arc<Self>,
        outcome: Result<(), Failure>,
        connection: AsyncSmtpConnection,
        messages: u32,
        permit: OwnedSemaphorePermit,
    ) -> Result<(), MailError> {
        let messages = messages.saturating_add(1);
        match outcome {
            Ok(()) if messages < self.limits.messages_per_connection => {
                self.keep(connection, messages);
            }
            // The relay is answering, so it gets its goodbye.
            Ok(()) | Err(Failure::Refused(_)) => close(connection).await,
            Err(_) => drop(connection),
        }
        drop(permit);
        outcome.map_err(MailError::from)
    }

    /// The driver's settings cannot have changed since the connection was
    /// opened: the send that used it borrows the driver.
    fn keep(self: &Arc<Self>, connection: AsyncSmtpConnection, messages: u32) {
        let mut state = self.state();
        let id = state.next_id;
        state.next_id = id.wrapping_add(1);
        let shared = Arc::downgrade(self);
        let idle_timeout = self.limits.idle_timeout;
        let timer = tokio::spawn(async move {
            tokio::time::sleep(idle_timeout).await;
            expire(&shared, id).await;
        });
        state.idle.push(Idle {
            id,
            runtime: Handle::current().id(),
            since: Instant::now(),
            messages,
            connection,
            timer: timer.abort_handle(),
        });
    }
}

/// Closes the idle connection `id`. It says `QUIT` only when a permit is free,
/// so a connection being closed counts towards the maximum too.
async fn expire(shared: &Weak<Shared>, id: u64) {
    let Some(shared) = shared.upgrade() else {
        return;
    };
    let permit = Arc::clone(&shared.busy).try_acquire_owned();
    let expired = {
        let mut state = shared.state();
        let index = state.idle.iter().position(|idle| idle.id == id);
        index.map(|index| state.idle.remove(index))
    };
    drop(shared);
    if let (Some(idle), Ok(permit)) = (expired, permit) {
        close(idle.connection).await;
        drop(permit);
    }
}

impl State {
    fn forget_idle(&mut self) {
        self.retain(|_| false);
    }

    /// Drops the idle connections `keep` refuses, which closes their sockets.
    fn retain(&mut self, mut keep: impl FnMut(&Idle) -> bool) {
        self.idle.retain(|idle| {
            let kept = keep(idle);
            if !kept {
                idle.timer.abort();
            }
            kept
        });
    }
}
