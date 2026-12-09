//! Named limits of the session service, each with its reason.

/// Calendar days that the live analysis reads when retention is on (ADR 0013 D5 rule 1): 7 days
/// hold 60 to 66 MB (ROADMAP §9), far below the service limit `MemoryMax=256M`, with room for the
/// web and the one heavy job of the queue.
pub const ANALYSIS_WINDOW_DAYS: u32 = 7;

/// The window on a small host (`MemTotal` below [`SMALL_RAM_MAX_BYTES`], owner decision Q1): there
/// the kernel and other programs share the RAM with the service.
pub const ANALYSIS_WINDOW_SMALL_DAYS: u32 = 3;

/// A board with 256 MB RAM reports about 230 MB `MemTotal`, the next common size (512 MB) about
/// 430 to 470 MB; 384 MiB lies between (ADR 0013 D5 rule 1).
pub const SMALL_RAM_MAX_BYTES: u64 = 384 * 1024 * 1024;

/// A daily summary counts the time before the first line and after the last line of a UTC day
/// as a monitor gap only when it is longer than this (seconds): the first tick of a day comes up to
/// one tick after midnight, and a late tick adds about one more (ADR 0013 D6 field `monitor_gaps_s`).
pub const DAILY_EDGE_SLACK_S: f64 = 2.0;
