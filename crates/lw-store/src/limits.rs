//! Thresholds of the store, each with its reason.

use std::time::Duration;

/// How long `close` waits for the compression that runs now. The waiting ones are cancelled at
/// once, so this covers one day file only. The service has `TimeoutStopSec=20`
/// (`deploy/linkwatch.service`): half of it stays for the rest of a stop.
pub(crate) const CLOSE_COMPRESS_WAIT: Duration = Duration::from_secs(10);
