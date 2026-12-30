//! keh4l build: what a finished delegation looks like once it has been handed
//! back to the parent agent — the [`ContentBlock::DelegationResults`] block a
//! transcript shows in place of the internal results frame (see
//! `crate::acp::delegation_notice`), and the live
//! `AcpEvent::DelegationResultsDelivered` event.
//!
//! [`ContentBlock::DelegationResults`]: crate::models::message::ContentBlock::DelegationResults

pub use codeg_protocol::agent::{
    DelegationResultsMode, DelegationResultsTask, DelegationWorktreeInfo,
};
