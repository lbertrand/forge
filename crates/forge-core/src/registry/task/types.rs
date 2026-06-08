use crate::pure::task_machine::TaskStatus;
use crate::registry::pulse::{Lease, TaskPulse};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct Task {
    pub id: String,
    pub blueprint: String,
    pub specification: String,
    pub title: String,
    #[serde(default = "crate::registry::migration::default_schema_version")]
    pub schema_version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub blocks: Vec<String>,
    pub ears_requirements: Vec<String>,
    #[serde(default)]
    pub bdd_scenarios: Vec<String>,

    /// Computed at runtime from pulse state. Not persisted in task file (S0012).
    #[serde(skip, default)]
    pub status: TaskStatus,

    /// Extra fields for machine-readable metadata. Persisted in MD comment (T09).
    #[serde(flatten, default)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

impl Default for Task {
    fn default() -> Self {
        Self {
            id: String::new(),
            blueprint: String::new(),
            specification: String::new(),
            title: String::new(),
            schema_version: crate::registry::migration::CURRENT_SCHEMA_VERSION,
            description: None,
            depends_on: Vec::new(),
            blocks: Vec::new(),
            ears_requirements: Vec::new(),
            bdd_scenarios: Vec::new(),
            status: TaskStatus::default(),
            extra: std::collections::BTreeMap::new(),
        }
    }
}

impl Task {
    /// Checks if the task is currently leased and the lease has not expired.
    pub fn is_leased(&self, pulse: &TaskPulse) -> bool {
        if let Some(lease_val) = pulse.extra.get("lease")
            && let Ok(lease) = serde_json::from_value::<Lease>(lease_val.clone())
        {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            return lease.expires_at_secs > now;
        }
        false
    }

    /// Attempts to lease the task for a specific agent.
    /// Returns true if the lease was acquired or renewed.
    pub fn lease_task(&mut self, pulse: &mut TaskPulse, agent: &str, duration_secs: u64) -> bool {
        if self.is_leased(pulse)
            && let Some(lease_val) = pulse.extra.get("lease")
            && let Ok(lease) = serde_json::from_value::<Lease>(lease_val.clone())
            && lease.agent != agent
        {
            return false;
        }

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let lease = Lease {
            agent: agent.to_string(),
            expires_at_secs: now + duration_secs,
            ..Default::default()
        };
        pulse
            .extra
            .insert("lease".to_string(), serde_json::to_value(lease).unwrap());
        true
    }

    /// Explicitly releases a lease.
    pub fn release_lease(&mut self, pulse: &mut TaskPulse) {
        pulse.extra.remove("lease");
    }
}
