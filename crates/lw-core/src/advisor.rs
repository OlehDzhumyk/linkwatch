//! The readiness advisor rules that read a report (docs/ADVISOR.md, phase "after incidents"). The
//! advisor of `check` lives in lw-check (`readiness`); this module holds only pure rules: no I/O,
//! no clock. It names no cause and changes no verdict.

pub mod escalate;
