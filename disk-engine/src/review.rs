//! Immutable, short-lived approvals. Scheduling never accepts a replacement draft.
use crate::{job::digest, EngineError};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FilesystemLimit {
    pub partition_guid: String,
    pub minimum: u64,
    pub maximum: u64,
    pub current_size: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Readiness {
    pub execution_scope: String,
    pub recovery_image_prepared: bool,
    pub safe_storage_verified: bool,
    pub blockers: Vec<String>,
}
impl Readiness {
    pub fn ready(&self) -> bool {
        self.execution_scope == "qemu_validation"
            && self.recovery_image_prepared
            && self.safe_storage_verified
            && self.blockers.is_empty()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reviewed<T> {
    pub plan_id: String,
    pub geometry_digest: String,
    pub expires_at_ms: u64,
    pub limits: Vec<FilesystemLimit>,
    pub readiness: Readiness,
    pub confirmation_text: String,
    pub payload: T,
}
pub struct Registry<T> {
    plans: HashMap<String, Reviewed<T>>,
}
impl<T> Default for Registry<T> {
    fn default() -> Self {
        Self {
            plans: HashMap::new(),
        }
    }
}
fn bad(message: &str) -> EngineError {
    EngineError::Invalid(message.into())
}
pub fn geometry_digest(value: &impl Serialize) -> Result<String, EngineError> {
    Ok(digest(
        &serde_json::to_vec(value).map_err(|e| bad(&e.to_string()))?,
    ))
}
pub fn random_id() -> Result<String, EngineError> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| bad(&e.to_string()))?;
    Ok(crate::job::hex(&bytes))
}
impl<T: Clone> Registry<T> {
    pub fn payload(&self, id: &str, now: u64) -> Result<T, EngineError> {
        let p = self.plans.get(id).ok_or_else(|| bad("Review is missing"))?;
        if now >= p.expires_at_ms {
            return Err(bad("Review expired"));
        }
        Ok(p.payload.clone())
    }
    pub fn insert(
        &mut self,
        geometry: &impl Serialize,
        payload: T,
        limits: Vec<FilesystemLimit>,
        readiness: Readiness,
        now: u64,
    ) -> Result<Reviewed<T>, EngineError> {
        self.plans.retain(|_, p| p.expires_at_ms > now);
        if self.plans.len() >= 64 {
            return Err(bad(
                "Too many active reviews; wait for an old review to expire",
            ));
        }
        let id = random_id()?;
        let review = Reviewed {
            confirmation_text: format!("APPLY {}", &id[..8]),
            plan_id: id.clone(),
            geometry_digest: geometry_digest(geometry)?,
            expires_at_ms: now
                .checked_add(600_000)
                .ok_or_else(|| bad("Review time overflow"))?,
            limits,
            readiness,
            payload,
        };
        self.plans.insert(id, review.clone());
        Ok(review)
    }
    pub fn get(
        &self,
        id: &str,
        geometry: &impl Serialize,
        now: u64,
    ) -> Result<Reviewed<T>, EngineError> {
        let p = self
            .plans
            .get(id)
            .ok_or_else(|| bad("Review is missing or already consumed"))?;
        if now >= p.expires_at_ms {
            return Err(bad("Review expired; review the current disk again"));
        }
        if geometry_digest(geometry)? != p.geometry_digest {
            return Err(bad("Disk geometry changed after review"));
        }
        Ok(p.clone())
    }
    pub fn mark_prepared(&mut self, id: &str, readiness: Readiness) -> Result<(), EngineError> {
        self.plans
            .get_mut(id)
            .ok_or_else(|| bad("Review is missing"))?
            .readiness = readiness;
        Ok(())
    }
    pub fn consume(
        &mut self,
        id: &str,
        geometry: &impl Serialize,
        now: u64,
        confirmation: &str,
        backup_ack: bool,
    ) -> Result<Reviewed<T>, EngineError> {
        let p = self.get(id, geometry, now)?;
        if confirmation != p.confirmation_text {
            return Err(bad("Type the exact reviewed confirmation"));
        }
        if !backup_ack {
            return Err(bad("Acknowledge the backup warning before scheduling"));
        }
        if !p.readiness.ready() {
            return Err(bad(
                "Recovery environment or surviving storage is not ready",
            ));
        }
        self.plans.remove(id);
        Ok(p)
    }
}
