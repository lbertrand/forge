use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IdentityError {
    #[error("global_id is deprecated and removed. Use specification_id, blueprint_id, and/or task_id.")]
    DeprecatedGlobalId,
    #[error("Missing specification_id")]
    MissingSpecificationId,
    #[error("Missing blueprint_id")]
    MissingBlueprintId,
    #[error("Missing task_id")]
    MissingTaskId,
    #[error("Missing blueprint_id and task_id")]
    MissingBlueprintAndTaskId,
    #[error("Invalid identity format: {0}")]
    InvalidFormat(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FacilityIdentity {
    pub specification_id: String,
    pub blueprint_id: Option<String>,
    pub task_id: Option<String>,
}

impl std::fmt::Display for FacilityIdentity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_canonical_id())
    }
}

impl FacilityIdentity {
    #[must_use]
    pub fn new(
        specification_id: impl Into<String>,
        blueprint_id: Option<String>,
        task_id: Option<String>,
    ) -> Self {
        Self {
            specification_id: specification_id.into(),
            blueprint_id,
            task_id,
        }
    }

    #[must_use]
    pub fn specification(specification_id: impl Into<String>) -> Self {
        Self {
            specification_id: specification_id.into(),
            blueprint_id: None,
            task_id: None,
        }
    }

    #[must_use]
    pub fn blueprint(
        specification_id: impl Into<String>,
        blueprint_id: impl Into<String>,
    ) -> Self {
        Self {
            specification_id: specification_id.into(),
            blueprint_id: Some(blueprint_id.into()),
            task_id: None,
        }
    }

    #[must_use]
    pub fn task(
        specification_id: impl Into<String>,
        blueprint_id: impl Into<String>,
        task_id: impl Into<String>,
    ) -> Self {
        Self {
            specification_id: specification_id.into(),
            blueprint_id: Some(blueprint_id.into()),
            task_id: Some(task_id.into()),
        }
    }

    pub fn from_canonical_id(id: &str) -> Result<Self, IdentityError> {
        let parts: Vec<&str> = id.split('-').collect();
        match parts.len() {
            1 => {
                if parts[0].is_empty() {
                    Err(IdentityError::InvalidFormat("empty identifier".to_string()))
                } else {
                    Ok(Self::specification(parts[0]))
                }
            }
            2 => {
                if parts[0].is_empty() || parts[1].is_empty() {
                    Err(IdentityError::InvalidFormat(
                        "empty identifier component".to_string(),
                    ))
                } else {
                    Ok(Self::blueprint(parts[0], parts[1]))
                }
            }
            3 => {
                if parts[0].is_empty() || parts[1].is_empty() || parts[2].is_empty() {
                    Err(IdentityError::InvalidFormat(
                        "empty identifier component".to_string(),
                    ))
                } else {
                    Ok(Self::task(parts[0], parts[1], parts[2]))
                }
            }
            _ => Err(IdentityError::InvalidFormat(format!(
                "Invalid canonical ID format: '{id}'. Expected Sxxx, Sxxx-Byyy, or Sxxx-Byyy-Tzz"
            ))),
        }
    }

    pub fn from_json(arguments: &serde_json::Value) -> Result<Self, IdentityError> {
        if arguments.get("global_id").is_some() {
            return Err(IdentityError::DeprecatedGlobalId);
        }

        let spec = arguments
            .get("specification_id")
            .and_then(|v| v.as_str())
            .ok_or(IdentityError::MissingSpecificationId)?;

        let bp = arguments
            .get("blueprint_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string);

        let task = arguments
            .get("task_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string);

        Ok(Self {
            specification_id: spec.to_string(),
            blueprint_id: bp,
            task_id: task,
        })
    }

    pub fn from_json_or_scope(
        arguments: &serde_json::Value,
        scope: Option<&str>,
    ) -> Result<Self, IdentityError> {
        if arguments.get("global_id").is_some() {
            return Err(IdentityError::DeprecatedGlobalId);
        }

        if let Some(spec) = arguments.get("specification_id").and_then(|v| v.as_str()) {
            let bp = arguments
                .get("blueprint_id")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            let task = arguments
                .get("task_id")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            return Ok(Self {
                specification_id: spec.to_string(),
                blueprint_id: bp,
                task_id: task,
            });
        }

        if let Some(scope_str) = scope {
            return Self::from_canonical_id(scope_str);
        }

        Err(IdentityError::MissingSpecificationId)
    }

    pub fn validate_specification(&self) -> Result<&str, IdentityError> {
        if self.specification_id.is_empty() {
            return Err(IdentityError::MissingSpecificationId);
        }
        Ok(&self.specification_id)
    }

    pub fn validate_blueprint(&self) -> Result<(&str, &str), IdentityError> {
        if self.specification_id.is_empty() {
            return Err(IdentityError::MissingSpecificationId);
        }
        match &self.blueprint_id {
            None => Err(IdentityError::MissingBlueprintId),
            Some(b) => Ok((&self.specification_id, b.as_str())),
        }
    }

    pub fn validate_task(&self) -> Result<(&str, &str, &str), IdentityError> {
        if self.specification_id.is_empty() {
            return Err(IdentityError::MissingSpecificationId);
        }
        match (&self.blueprint_id, &self.task_id) {
            (None, None) => Err(IdentityError::MissingBlueprintAndTaskId),
            (None, Some(_)) => Err(IdentityError::MissingBlueprintId),
            (Some(_), None) => Err(IdentityError::MissingTaskId),
            (Some(b), Some(t)) => Ok((&self.specification_id, b.as_str(), t.as_str())),
        }
    }

    #[must_use]
    pub fn to_canonical_id(&self) -> String {
        match (&self.blueprint_id, &self.task_id) {
            (Some(b), Some(t)) => format!("{}-{}-{}", self.specification_id, b, t),
            (Some(b), None) => format!("{}-{}", self.specification_id, b),
            (None, _) => self.specification_id.clone(),
        }
    }

    #[must_use]
    pub fn to_registry_path(&self) -> PathBuf {
        let base = Path::new("forge/registry/specifications").join(&self.specification_id);
        match (&self.blueprint_id, &self.task_id) {
            (Some(b), Some(t)) => {
                let t_clean = t.strip_suffix(".md").unwrap_or(t);
                base.join("blueprints")
                    .join(b)
                    .join("tasks")
                    .join(format!("{t_clean}.md"))
            }
            (Some(b), None) => {
                let b_clean = b.strip_suffix(".md").unwrap_or(b);
                base.join("blueprints")
                    .join(b_clean)
                    .join("blueprint.md")
            }
            (None, _) => base.join("specification.md"),
        }
    }

    #[must_use]
    pub fn to_workspace_path(&self, project_root: &Path) -> PathBuf {
        project_root.join(self.to_registry_path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn should_derive_canonical_id_and_registry_path_for_task() {
        let id = FacilityIdentity::task("S0001", "B001", "T01");
        assert_eq!(id.to_canonical_id(), "S0001-B001-T01");
        assert_eq!(id.to_string(), "S0001-B001-T01");
        assert_eq!(
            id.to_registry_path(),
            PathBuf::from("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md")
        );
        let root = Path::new("/tmp/test");
        assert_eq!(
            id.to_workspace_path(root),
            root.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md")
        );
    }

    #[test]
    fn should_derive_canonical_id_and_registry_path_for_blueprint_and_spec() {
        let bp_id = FacilityIdentity::blueprint("S0001", "B001");
        assert_eq!(bp_id.to_canonical_id(), "S0001-B001");
        assert_eq!(
            bp_id.to_registry_path(),
            PathBuf::from("forge/registry/specifications/S0001/blueprints/B001/blueprint.md")
        );

        let spec_id = FacilityIdentity::specification("S0001");
        assert_eq!(spec_id.to_canonical_id(), "S0001");
        assert_eq!(
            spec_id.to_registry_path(),
            PathBuf::from("forge/registry/specifications/S0001/specification.md")
        );

        let general_id = FacilityIdentity::new(
            "S0001",
            Some("B001".to_string()),
            Some("T01.md".to_string()),
        );
        assert_eq!(
            general_id.to_registry_path(),
            PathBuf::from("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md")
        );
        let bp_clean = FacilityIdentity::new("S0001", Some("B001.md".to_string()), None);
        assert_eq!(
            bp_clean.to_registry_path(),
            PathBuf::from("forge/registry/specifications/S0001/blueprints/B001/blueprint.md")
        );
    }

    #[test]
    fn should_fail_validation_when_hierarchy_is_incomplete() {
        let spec_only = FacilityIdentity::specification("S0001");
        let task_err = spec_only.validate_task().unwrap_err();
        assert_eq!(task_err, IdentityError::MissingBlueprintAndTaskId);
        assert!(task_err
            .to_string()
            .to_lowercase()
            .contains("missing blueprint_id and task_id"));

        let bp_err = spec_only.validate_blueprint().unwrap_err();
        assert_eq!(bp_err, IdentityError::MissingBlueprintId);

        let valid_spec = spec_only.validate_specification().unwrap();
        assert_eq!(valid_spec, "S0001");

        let bp = FacilityIdentity::blueprint("S0001", "B001");
        assert_eq!(
            bp.validate_task().unwrap_err(),
            IdentityError::MissingTaskId
        );
        let (s, b) = bp.validate_blueprint().unwrap();
        assert_eq!((s, b), ("S0001", "B001"));

        let empty_spec = FacilityIdentity::specification("");
        assert_eq!(
            empty_spec.validate_specification().unwrap_err(),
            IdentityError::MissingSpecificationId
        );
        assert_eq!(
            empty_spec.validate_blueprint().unwrap_err(),
            IdentityError::MissingSpecificationId
        );
        assert_eq!(
            empty_spec.validate_task().unwrap_err(),
            IdentityError::MissingSpecificationId
        );

        let no_bp_with_task = FacilityIdentity::new("S0001", None, Some("T01".to_string()));
        assert_eq!(
            no_bp_with_task.validate_task().unwrap_err(),
            IdentityError::MissingBlueprintId
        );
    }

    #[test]
    fn should_parse_canonical_id_correctly() {
        let t = FacilityIdentity::from_canonical_id("S0001-B001-T01").unwrap();
        assert_eq!(t, FacilityIdentity::task("S0001", "B001", "T01"));

        let b = FacilityIdentity::from_canonical_id("S0001-B001").unwrap();
        assert_eq!(b, FacilityIdentity::blueprint("S0001", "B001"));

        let s = FacilityIdentity::from_canonical_id("S0001").unwrap();
        assert_eq!(s, FacilityIdentity::specification("S0001"));

        assert_eq!(
            FacilityIdentity::from_canonical_id("").unwrap_err(),
            IdentityError::InvalidFormat("empty identifier".to_string())
        );
        assert_eq!(
            FacilityIdentity::from_canonical_id("S1-").unwrap_err(),
            IdentityError::InvalidFormat("empty identifier component".to_string())
        );
        assert_eq!(
            FacilityIdentity::from_canonical_id("S1-B1-").unwrap_err(),
            IdentityError::InvalidFormat("empty identifier component".to_string())
        );
        assert!(matches!(
            FacilityIdentity::from_canonical_id("S1-B1-T1-EXTRA"),
            Err(IdentityError::InvalidFormat(_))
        ));
    }

    #[test]
    fn should_reject_global_id_in_from_json_and_from_json_or_scope() {
        let with_gid = json!({
            "global_id": "S0001-B001-T01"
        });
        assert_eq!(
            FacilityIdentity::from_json(&with_gid).unwrap_err(),
            IdentityError::DeprecatedGlobalId
        );
        assert_eq!(
            FacilityIdentity::from_json_or_scope(&with_gid, Some("S0001-B001-T01")).unwrap_err(),
            IdentityError::DeprecatedGlobalId
        );
    }

    #[test]
    fn should_parse_from_json_and_fallback_to_scope() {
        let valid_json = json!({
            "specification_id": "S0001",
            "blueprint_id": "B001",
            "task_id": "T01"
        });
        let parsed = FacilityIdentity::from_json(&valid_json).unwrap();
        assert_eq!(parsed, FacilityIdentity::task("S0001", "B001", "T01"));

        let empty_json = json!({});
        assert_eq!(
            FacilityIdentity::from_json(&empty_json).unwrap_err(),
            IdentityError::MissingSpecificationId
        );

        let from_scope =
            FacilityIdentity::from_json_or_scope(&empty_json, Some("S0024-B001-T02")).unwrap();
        assert_eq!(
            from_scope,
            FacilityIdentity::task("S0024", "B001", "T02")
        );

        assert_eq!(
            FacilityIdentity::from_json_or_scope(&empty_json, None).unwrap_err(),
            IdentityError::MissingSpecificationId
        );
    }
}
