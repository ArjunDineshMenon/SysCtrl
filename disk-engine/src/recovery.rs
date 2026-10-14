//! Durable sequential batch execution. Backends must verify observed state;
//! journal intent alone is never proof that an interrupted OS operation finished.
use crate::{
    durable::Journal,
    gpt::{GptCreatePlan, GptMovePlan},
    job::{Operation, VerifiedJob},
    EngineError,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Preparing,
    Prepared,
    Scheduled,
    Running,
    Interrupted,
    Failed,
    AwaitingWindowsVerification,
    Completed,
    Cancelled,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperationResult {
    pub index: usize,
    pub verified: bool,
    pub message: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Status {
    pub version: u32,
    pub job_id: String,
    pub job_digest: String,
    pub state: State,
    pub operation_index: usize,
    pub writes_started: bool,
    pub results: Vec<OperationResult>,
    pub active_move: Option<GptMovePlan>,
    pub active_create: Option<GptCreatePlan>,
    pub creation_metadata_verified: bool,
    pub error: Option<String>,
}
pub trait Backend {
    fn preflight(&mut self, approval: &VerifiedJob, status: &Status) -> Result<(), EngineError>;
    fn execute(
        &mut self,
        approval: &VerifiedJob,
        operation: &Operation,
        status: &mut Status,
        journal: &mut Journal,
    ) -> Result<OperationResult, EngineError>;
    fn verify_final(&mut self, approval: &VerifiedJob) -> Result<(), EngineError>;
    fn restore_normal_boot(&mut self, approval: &VerifiedJob) -> Result<(), EngineError>;
}
fn bad(message: &str) -> EngineError {
    EngineError::RecoveryRequired(message.into())
}
pub fn load_or_initialize(
    approval: &VerifiedJob,
    journal: &mut Journal,
) -> Result<Status, EngineError> {
    let initial = Status {
        version: 1,
        job_id: approval.job().job_id.clone(),
        job_digest: approval.digest().into(),
        state: State::Prepared,
        operation_index: 0,
        writes_started: false,
        results: vec![],
        active_move: None,
        active_create: None,
        creation_metadata_verified: false,
        error: None,
    };
    let status = match journal.read::<Status>()? {
        Some(status) => status,
        None => {
            journal.initialize(&initial)?;
            initial
        }
    };
    validate_status(approval, status)
}
/// Existing jobs must never acquire fresh preparation state from an empty
/// journal. Observation, cancellation and completion are not initialization.
pub fn load_existing(approval: &VerifiedJob, journal: &mut Journal) -> Result<Status, EngineError> {
    let status = journal.read::<Status>()?.ok_or_else(|| {
        bad("The existing recovery checkpoint is missing. Preserve the job; do not initialize or reschedule it.")
    })?;
    validate_status(approval, status)
}
fn validate_status(approval: &VerifiedJob, status: Status) -> Result<Status, EngineError> {
    if status.version != 1
        || status.job_id != approval.job().job_id
        || status.job_digest != approval.digest()
        || status.operation_index > approval.job().operations.len()
        || status.results.len() != status.operation_index
        || status
            .results
            .iter()
            .enumerate()
            .any(|(index, result)| result.index != index || !result.verified)
    {
        return Err(bad(
            "Recovery state does not match the signed job or verified results",
        ));
    }
    Ok(status)
}
pub fn run(
    approval: &VerifiedJob,
    journal: &mut Journal,
    backend: &mut impl Backend,
    retry_failed: bool,
) -> Result<Status, EngineError> {
    let mut status = load_existing(approval, journal)?;
    if matches!(status.state, State::Preparing | State::Prepared) {
        return Err(bad("Recovery preparation is not permission to execute; confirm and schedule the reviewed job first"));
    }
    if matches!(status.state, State::Cancelled | State::Completed) {
        return Ok(status);
    }
    if status.state == State::Failed && !retry_failed {
        return Err(bad(
            "The job stopped on an error. An explicit verified retry is required.",
        ));
    }
    if let Err(error) = backend.preflight(approval, &status) {
        return fail(journal, status, error.to_string());
    }
    while status.operation_index < approval.job().operations.len() {
        status.state = State::Running;
        status.error = None;
        status.writes_started = true;
        // Both slots must contain intent before a destructive backend call.
        journal.write(&status)?;
        journal.write(&status)?;
        let operation = &approval.job().operations[status.operation_index];
        match backend.execute(approval, operation, &mut status, journal) {
            Ok(result) if result.verified && result.index == status.operation_index => {
                status.results.push(result);
                status.operation_index += 1;
                status.active_move = None;
                status.active_create = None;
                status.creation_metadata_verified = false;
                journal.write(&status)?;
                journal.write(&status)?;
            }
            Ok(_) => {
                return fail(
                    journal,
                    status,
                    "The operation did not provide matching verified readback".into(),
                )
            }
            Err(error) => {
                let interrupted = matches!(error, EngineError::Interrupted(_));
                status.state = if interrupted {
                    State::Interrupted
                } else {
                    State::Failed
                };
                status.error = Some(error.to_string());
                journal.write(&status)?;
                return Err(error);
            }
        }
    }
    if let Err(error) = backend.verify_final(approval) {
        return fail(journal, status, error.to_string());
    }
    status.state = State::AwaitingWindowsVerification;
    journal.write(&status)?;
    journal.write(&status)?;
    if let Err(error) = backend.restore_normal_boot(approval) {
        return fail(journal, status, error.to_string());
    }
    Ok(status)
}
fn fail(journal: &mut Journal, mut status: Status, error: String) -> Result<Status, EngineError> {
    status.state = State::Failed;
    status.error = Some(error.clone());
    journal.write(&status)?;
    Err(bad(&error))
}
pub fn cancel_before_execution(
    journal: &mut Journal,
    approval: &VerifiedJob,
) -> Result<Status, EngineError> {
    let mut status = load_existing(approval, journal)?;
    if status.writes_started || status.operation_index != 0 {
        return Err(bad(
            "Cancellation is unavailable after writes begin until a verified boot-safe boundary",
        ));
    }
    status.state = State::Cancelled;
    journal.write(&status)?;
    journal.write(&status)?;
    Ok(status)
}
pub fn complete_after_windows_verification(
    journal: &mut Journal,
    approval: &VerifiedJob,
    verified: bool,
) -> Result<Status, EngineError> {
    let mut status = load_existing(approval, journal)?;
    if status.state != State::AwaitingWindowsVerification
        || !verified
        || status.operation_index != approval.job().operations.len()
    {
        return Err(bad(
            "Windows final layout and filesystem verification is required before completion",
        ));
    }
    status.state = State::Completed;
    journal.write(&status)?;
    journal.write(&status)?;
    Ok(status)
}
