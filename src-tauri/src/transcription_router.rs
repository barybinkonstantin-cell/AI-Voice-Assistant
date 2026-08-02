#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteAction {
    RetryCloud,
    UseLocal,
    PersistFailure,
}

pub fn next_action(attempt: u8, retryable: bool, local_available: bool) -> RouteAction {
    if attempt == 0 && retryable {
        RouteAction::RetryCloud
    } else if local_available {
        RouteAction::UseLocal
    } else {
        RouteAction::PersistFailure
    }
}

#[cfg(test)]
mod tests {
    use super::{next_action, RouteAction};
    use crate::transcribe::ApiFailureKind;

    #[test]
    fn retries_retryable_cloud_failures_once() {
        for kind in [
            ApiFailureKind::Network,
            ApiFailureKind::Timeout,
            ApiFailureKind::Http(408),
            ApiFailureKind::Http(429),
            ApiFailureKind::Http(500),
        ] {
            assert_eq!(
                next_action(0, kind.is_retryable(), true),
                RouteAction::RetryCloud
            );
        }
    }

    #[test]
    fn does_not_retry_non_retryable_cloud_failures() {
        for kind in [ApiFailureKind::Http(400), ApiFailureKind::Http(401)] {
            assert_eq!(
                next_action(0, kind.is_retryable(), true),
                RouteAction::UseLocal
            );
        }
    }

    #[test]
    fn uses_local_or_persists_after_the_single_retry() {
        assert_eq!(next_action(1, true, true), RouteAction::UseLocal);
        assert_eq!(next_action(1, true, false), RouteAction::PersistFailure);
    }
}
