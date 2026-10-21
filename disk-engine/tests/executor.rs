//! State-machine tests use a fake OS backend, not physical/VM validation.
mod common;
use sysctrl_disk_engine::{
    durable::Journal,
    job::*,
    recovery::{self, Backend, OperationResult, State, Status},
    EngineError,
};
fn approval() -> VerifiedJob {
    let mib = 1_048_576;
    let guid = "11111111-1111-1111-1111-111111111111";
    let p = Partition {
        guid: "22222222-2222-2222-2222-222222222222".into(),
        type_guid: "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7".into(),
        offset: mib,
        size: 100 * mib,
        attributes: 0,
    };
    let job = RecoveryJob {
        version: 1,
        job_id: "a".repeat(32),
        execution_scope: "qemu_validation".into(),
        disk: DiskIdentity {
            guid: guid.into(),
            size: 1024 * mib,
            logical_sector: 512,
            serial: None,
        },
        baseline: vec![p.clone()],
        operations: vec![Operation::Move {
            partition_guid: p.guid.clone(),
            from: p.offset,
            to: 200 * mib,
            size: p.size,
        }],
        storage: StorageLocation {
            disk_guid: "33333333-3333-3333-3333-333333333333".into(),
            partition_guid: "44444444-4444-4444-4444-444444444444".into(),
            range: Range {
                offset: mib,
                length: 100 * mib,
            },
        },
        boot: BootApproval {
            recovery_entry: "55555555-5555-5555-5555-555555555555".into(),
            original_default: "66666666-6666-6666-6666-666666666666".into(),
            original_timeout: 20,
            windows_partition_guid: p.guid,
        },
        acknowledged_backup_warning: true,
    };
    let (signed, trust) = sign(&job).unwrap();
    VerifiedJob::verify(&signed, &trust).unwrap()
}
#[derive(Default)]
struct Fake {
    changed: bool,
    setters: u32,
    interrupt: bool,
    reject: bool,
    final_failure: bool,
    boot_failure: bool,
    restored: bool,
}
fn schedule(approval: &VerifiedJob, journal: &mut Journal) {
    let mut status = recovery::load_or_initialize(approval, journal).unwrap();
    assert_eq!(status.state, State::Prepared);
    status.state = State::Scheduled;
    journal.write(&status).unwrap();
    journal.write(&status).unwrap();
}
#[test]
fn existing_job_apis_never_initialize_an_empty_checkpoint() {
    let approval = approval();
    let directory = common::tempdir().unwrap();
    let path = directory.path().join("job.journal");
    let journal = Journal::open(&path).unwrap();
    drop(journal);
    let before = std::fs::read(&path).unwrap();
    let mut journal = Journal::open(&path).unwrap();
    assert!(recovery::load_existing(&approval, &mut journal).is_err());
    assert!(recovery::cancel_before_execution(&mut journal, &approval).is_err());
    assert!(recovery::complete_after_windows_verification(&mut journal, &approval, true).is_err());
    let mut backend = Fake::default();
    assert!(recovery::run(&approval, &mut journal, &mut backend, true).is_err());
    assert_eq!(backend.setters, 0);
    drop(journal);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let mut journal = Journal::open(&path).unwrap();
    schedule(&approval, &mut journal);
    drop(journal);
    let before = std::fs::read(&path).unwrap();
    let mut journal = Journal::open(&path).unwrap();
    assert_eq!(
        recovery::load_existing(&approval, &mut journal)
            .unwrap()
            .state,
        State::Scheduled
    );
    drop(journal);
    assert_eq!(std::fs::read(&path).unwrap(), before);
}
impl Backend for Fake {
    fn preflight(&mut self, _approval: &VerifiedJob, _status: &Status) -> Result<(), EngineError> {
        Ok(())
    }
    fn execute(
        &mut self,
        _approval: &VerifiedJob,
        _operation: &Operation,
        status: &mut Status,
        journal: &mut Journal,
    ) -> Result<OperationResult, EngineError> {
        let intent = journal.read::<Status>()?.unwrap();
        assert_eq!(intent.state, State::Running);
        assert!(intent.writes_started);
        if self.reject {
            return Err(EngineError::RecoveryRequired("driver rejected".into()));
        }
        if !self.changed {
            self.changed = true;
            self.setters += 1;
        }
        if self.interrupt {
            self.interrupt = false;
            return Err(EngineError::Interrupted(
                "worker terminated after setter".into(),
            ));
        }
        Ok(OperationResult {
            index: status.operation_index,
            verified: true,
            message: "Fake readback verified".into(),
        })
    }
    fn verify_final(&mut self, _approval: &VerifiedJob) -> Result<(), EngineError> {
        if self.final_failure {
            Err(EngineError::RecoveryRequired("final mismatch".into()))
        } else {
            Ok(())
        }
    }
    fn restore_normal_boot(&mut self, _approval: &VerifiedJob) -> Result<(), EngineError> {
        if self.boot_failure {
            Err(EngineError::RecoveryRequired("boot restore failed".into()))
        } else {
            self.restored = true;
            Ok(())
        }
    }
}
#[test]
fn interrupted_os_change_is_reconciled_without_duplicate_setter() {
    let dir = common::tempdir().unwrap();
    let mut journal = Journal::open(&dir.path().join("job.journal")).unwrap();
    let approval = approval();
    let mut backend = Fake {
        interrupt: true,
        ..Default::default()
    };
    schedule(&approval, &mut journal);
    assert!(recovery::run(&approval, &mut journal, &mut backend, false).is_err());
    assert!(!backend.restored);
    assert_eq!(
        journal.read::<Status>().unwrap().unwrap().state,
        State::Interrupted
    );
    let status = recovery::run(&approval, &mut journal, &mut backend, false).unwrap();
    assert_eq!(status.state, State::AwaitingWindowsVerification);
    assert_eq!(backend.setters, 1);
    assert!(backend.restored);
    assert!(recovery::complete_after_windows_verification(&mut journal, &approval, false).is_err());
    assert_eq!(
        recovery::complete_after_windows_verification(&mut journal, &approval, true)
            .unwrap()
            .state,
        State::Completed
    );
}
#[test]
fn rejection_requires_explicit_retry_and_never_restores_boot() {
    let dir = common::tempdir().unwrap();
    let mut journal = Journal::open(&dir.path().join("job.journal")).unwrap();
    let approval = approval();
    let mut backend = Fake {
        reject: true,
        ..Default::default()
    };
    schedule(&approval, &mut journal);
    assert!(recovery::run(&approval, &mut journal, &mut backend, false).is_err());
    assert_eq!(backend.setters, 0);
    backend.reject = false;
    assert!(recovery::run(&approval, &mut journal, &mut backend, false).is_err());
    assert_eq!(backend.setters, 0);
    assert!(recovery::run(&approval, &mut journal, &mut backend, true).is_ok());
    assert_eq!(backend.setters, 1);
}
#[test]
fn final_and_boot_failures_keep_job_failed_and_cancellation_is_not_rollback() {
    for boot_failure in [false, true] {
        let dir = common::tempdir().unwrap();
        let mut journal = Journal::open(&dir.path().join("job.journal")).unwrap();
        let approval = approval();
        let mut backend = Fake {
            boot_failure,
            final_failure: !boot_failure,
            ..Default::default()
        };
        schedule(&approval, &mut journal);
        assert!(recovery::run(&approval, &mut journal, &mut backend, false).is_err());
        assert!(!backend.restored);
        assert_eq!(
            journal.read::<Status>().unwrap().unwrap().state,
            State::Failed
        );
        assert!(recovery::cancel_before_execution(&mut journal, &approval).is_err());
    }
}
#[test]
fn cancellation_before_start_never_calls_backend() {
    let dir = common::tempdir().unwrap();
    let mut journal = Journal::open(&dir.path().join("job.journal")).unwrap();
    let approval = approval();
    recovery::load_or_initialize(&approval, &mut journal).unwrap();
    recovery::cancel_before_execution(&mut journal, &approval).unwrap();
    let mut backend = Fake::default();
    assert_eq!(
        recovery::run(&approval, &mut journal, &mut backend, false)
            .unwrap()
            .state,
        State::Cancelled
    );
    assert_eq!(backend.setters, 0);
    assert!(!backend.restored);
}

#[test]
fn missing_or_preparing_journal_never_authorizes_writes() {
    let dir = common::tempdir().unwrap();
    let approval = approval();
    let mut journal = Journal::open(&dir.path().join("job.journal")).unwrap();
    let mut backend = Fake::default();
    assert!(recovery::run(&approval, &mut journal, &mut backend, true).is_err());
    assert!(journal.read::<Status>().unwrap().is_none());
    let mut status = recovery::load_or_initialize(&approval, &mut journal).unwrap();
    assert_eq!(status.state, State::Prepared);
    for phase in [State::Prepared, State::Preparing] {
        status.state = phase.clone();
        journal.write(&status).unwrap();
        journal.write(&status).unwrap();
        assert!(recovery::run(&approval, &mut journal, &mut backend, true).is_err());
        assert_eq!(journal.read::<Status>().unwrap().unwrap().state, phase);
        assert_eq!(backend.setters, 0);
        assert!(!backend.restored);
    }
}
