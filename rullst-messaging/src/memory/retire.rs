//! Consumer-group retirement for the process-local broker.

use super::InMemoryBroker;
use crate::{Clock, MessagingError, Result, RetireGroupReceipt, RetireGroupRequest};

impl<C: Clock> InMemoryBroker<C> {
    pub(super) async fn retire_group_inner(
        &self,
        request: RetireGroupRequest,
    ) -> Result<RetireGroupReceipt> {
        let mut state = self.state.lock().await;
        let Some(subscription) = state
            .topics
            .get_mut(request.topic())
            .and_then(|topic| topic.subscriptions.remove(request.group()))
        else {
            return Ok(RetireGroupReceipt::new(false, 0));
        };
        for lease in subscription.in_flight.values() {
            state.leases.remove(&lease.token);
        }
        let unfinished = subscription
            .pending
            .len()
            .checked_add(subscription.in_flight.len())
            .ok_or(MessagingError::InternalState {
                context: "retired delivery count",
            })?;
        state.subscriptions =
            state
                .subscriptions
                .checked_sub(1)
                .ok_or(MessagingError::InternalState {
                    context: "subscription decrement",
                })?;
        tracing::debug!(
            namespace = %self.config.namespace(),
            topic = %request.topic(),
            group = %request.group(),
            unfinished,
            "messaging consumer group retired"
        );
        Ok(RetireGroupReceipt::new(true, unfinished))
    }
}
