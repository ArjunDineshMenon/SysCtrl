use sysctrl_disk_engine::review::{Readiness, Registry};
fn ready() -> Readiness {
    Readiness {
        execution_scope: "qemu_validation".into(),
        recovery_image_prepared: true,
        safe_storage_verified: true,
        blockers: vec![],
    }
}
#[test]
fn approval_is_bound_expiring_exact_and_single_use() {
    let mut registry = Registry::default();
    let plan = registry
        .insert(
            &vec![1, 2],
            vec!["original operation"],
            vec![],
            ready(),
            100,
        )
        .unwrap();
    assert!(registry.get(&plan.plan_id, &vec![1, 3], 101).is_err());
    assert!(registry.get(&plan.plan_id, &vec![1, 2], 600_100).is_err());
    assert!(registry
        .consume(&plan.plan_id, &vec![1, 2], 101, "APPLY", true)
        .is_err());
    assert!(registry
        .consume(
            &plan.plan_id,
            &vec![1, 2],
            101,
            &plan.confirmation_text,
            false
        )
        .is_err());
    let approved = registry
        .consume(
            &plan.plan_id,
            &vec![1, 2],
            101,
            &plan.confirmation_text,
            true,
        )
        .unwrap();
    assert_eq!(approved.payload, vec!["original operation"]);
    assert!(registry
        .consume(
            &plan.plan_id,
            &vec![1, 2],
            102,
            &plan.confirmation_text,
            true
        )
        .is_err());
}
#[test]
fn preparation_cannot_enable_physical_scope_or_skip_surviving_storage() {
    let mut registry = Registry::default();
    let mut readiness = ready();
    readiness.safe_storage_verified = false;
    let p = registry.insert(&1, (), vec![], readiness, 0).unwrap();
    assert!(registry
        .consume(&p.plan_id, &1, 1, &p.confirmation_text, true)
        .is_err());
    let mut readiness = ready();
    readiness.execution_scope = "physical".into();
    registry.mark_prepared(&p.plan_id, readiness).unwrap();
    assert!(registry
        .consume(&p.plan_id, &1, 1, &p.confirmation_text, true)
        .is_err());
    registry.mark_prepared(&p.plan_id, ready()).unwrap();
    assert!(registry
        .consume(&p.plan_id, &1, 1, &p.confirmation_text, true)
        .is_ok());
}
