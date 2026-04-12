use super::*;

proptest! {
    #[test]
    fn test_manifest_serialization_roundtrip(mut manifest in any::<Manifest>()) {
        // Clear fields that are #[serde(skip)]
        for spec in &mut manifest.specifications {
            spec.computed_status = crate::pure::task_machine::SpecificationStatus::default();
            for bp in &mut spec.blueprints {
                bp.computed_status = crate::pure::task_machine::BlueprintStatus::default();
                for task in &mut bp.tasks {
                    task.status = crate::pure::task_machine::TaskStatus::default();
                }
            }
        }

        let serialized = serde_json::to_string(&manifest).unwrap();
        let deserialized: Manifest = serde_json::from_str(&serialized).unwrap();
        assert_eq!(manifest, deserialized);
    }

    #[test]
    fn test_task_serialization_roundtrip(mut task in any::<Task>()) {
        // Clear fields that are #[serde(skip)]
        task.status = crate::pure::task_machine::TaskStatus::default();
        task.findings = Vec::new();
        task.review = None;

        let serialized = serde_json::to_string(&task).unwrap();
        let deserialized: Task = serde_json::from_str(&serialized).unwrap();
        assert_eq!(task, deserialized);
    }

    #[test]
    fn test_task_pulse_serialization_roundtrip(pulse in any::<TaskPulse>()) {
        let serialized = serde_json::to_string(&pulse).unwrap();
        let deserialized: TaskPulse = serde_json::from_str(&serialized).unwrap();
        assert_eq!(pulse, deserialized);
    }

    #[test]
    fn test_error_context_serialization_roundtrip(ctx in any::<ErrorContext>()) {
        let serialized = serde_json::to_string(&ctx).unwrap();
        let deserialized: ErrorContext = serde_json::from_str(&serialized).unwrap();
        assert_eq!(ctx, deserialized);
    }

    #[test]
    fn test_lease_serialization_roundtrip(lease in any::<Lease>()) {
        let serialized = serde_json::to_string(&lease).unwrap();
        let deserialized: Lease = serde_json::from_str(&serialized).unwrap();
        assert_eq!(lease, deserialized);
    }

    #[test]
    fn test_finding_serialization_roundtrip(finding in any::<Finding>()) {
        let serialized = serde_json::to_string(&finding).unwrap();
        let deserialized: Finding = serde_json::from_str(&serialized).unwrap();
        assert_eq!(finding, deserialized);
    }

    #[test]
    fn test_checkpoint_serialization_roundtrip(checkpoint in any::<Checkpoint>()) {
        let serialized = serde_json::to_string(&checkpoint).unwrap();
        let deserialized: Checkpoint = serde_json::from_str(&serialized).unwrap();
        assert_eq!(checkpoint, deserialized);
    }

    #[test]
    fn test_lesson_serialization_roundtrip(lesson in any::<Lesson>()) {
        let serialized = serde_json::to_string(&lesson).unwrap();
        let deserialized: Lesson = serde_json::from_str(&serialized).unwrap();
        assert_eq!(lesson, deserialized);
    }

    #[test]
    fn test_blueprint_serialization_roundtrip(blueprint in any::<crate::registry::Blueprint>()) {
        let serialized = serde_json::to_string(&blueprint).unwrap();
        let mut deserialized: crate::registry::Blueprint = serde_json::from_str(&serialized).unwrap();
        // tasks is skip_serializing, so it won't roundtrip.
        deserialized.tasks = blueprint.tasks.clone();
        assert_eq!(blueprint, deserialized);
    }

    #[test]
    fn test_review_package_serialization_roundtrip(package in any::<ReviewPackage>()) {
        let serialized = serde_json::to_string(&package).unwrap();
        let deserialized: ReviewPackage = serde_json::from_str(&serialized).unwrap();
        assert_eq!(package, deserialized);
    }

    #[test]
    fn test_pulse_context_serialization_roundtrip(context in any::<PulseContext>()) {
        let serialized = serde_json::to_string(&context).unwrap();
        let deserialized: PulseContext = serde_json::from_str(&serialized).unwrap();
        assert_eq!(context, deserialized);
    }

    #[test]
    fn test_crisis_serialization_roundtrip(crisis in any::<Crisis>()) {
        let serialized = serde_json::to_string(&crisis).unwrap();
        let deserialized: Crisis = serde_json::from_str(&serialized).unwrap();
        assert_eq!(crisis, deserialized);
    }
}
