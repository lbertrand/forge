use anyhow::Result;
use serde_json::Value;

/// The current schema version of the facility.
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

/// Returns the default schema version for serde.
#[must_use]
pub fn default_schema_version() -> u32 {
    CURRENT_SCHEMA_VERSION
}

/// Returns the default MigrationEngine with all registered migrations.
#[must_use]
pub fn get_migration_engine() -> MigrationEngine {
    let mut engine = MigrationEngine::new(CURRENT_SCHEMA_VERSION);

    // Register migrations here
    engine.register(Box::new(V0ToV1));

    engine
}

struct V0ToV1;

impl SchemaMigration for V0ToV1 {
    fn source_version(&self) -> u32 {
        0
    }
    fn to_version(&self) -> u32 {
        1
    }
    fn up(&self, data: Value) -> Result<Value> {
        // Identity migration for V0 to V1
        Ok(data)
    }
}

/// A single schema migration transformation.
pub trait SchemaMigration: Send + Sync {
    /// The version this migration starts from.
    fn source_version(&self) -> u32;

    /// The version this migration reaches.
    fn to_version(&self) -> u32;

    /// Performs the upward transformation on the JSON object.
    fn up(&self, data: Value) -> Result<Value>;
}

/// Manages registration and execution of migration chains.
pub struct MigrationEngine {
    migrations: Vec<Box<dyn SchemaMigration>>,
    target_version: u32,
}

impl MigrationEngine {
    /// Creates a new MigrationEngine for the given target version.
    #[must_use]
    pub fn new(target_version: u32) -> Self {
        Self {
            migrations: Vec::new(),
            target_version,
        }
    }

    /// Registers a new migration.
    pub fn register(&mut self, migration: Box<dyn SchemaMigration>) {
        self.migrations.push(migration);
        // Ensure migrations are sorted by source_version
        self.migrations.sort_by_key(|m| m.source_version());
    }

    /// Migrates a JSON object to the target version.
    pub fn migrate(&self, mut data: Value) -> Result<Value> {
        let mut current_version = self.get_version(&data);

        if current_version == self.target_version {
            return Ok(data);
        }

        if current_version > self.target_version {
            return Err(anyhow::anyhow!(
                "Unsupported future state: data version {} is higher than target version {}",
                current_version,
                self.target_version
            ));
        }

        while current_version < self.target_version {
            let migration = self
                .migrations
                .iter()
                .find(|m| m.source_version() == current_version);

            match migration {
                Some(m) => {
                    data = m.up(data)?;
                    let next_version = m.to_version();
                    if next_version <= current_version {
                        return Err(anyhow::anyhow!(
                            "Circular or regressive migration detected: {current_version} -> {next_version}"
                        ));
                    }
                    current_version = next_version;

                    // Update the schema_version in the JSON
                    if let Some(obj) = data.as_object_mut() {
                        obj.insert("schema_version".to_string(), Value::from(current_version));
                    }
                }
                None => {
                    return Err(anyhow::anyhow!(
                        "No migration found for version {current_version}"
                    ));
                }
            }
        }

        Ok(data)
    }

    /// Returns the schema_version of the given JSON object, defaulting to 0.
    pub fn get_version(&self, data: &Value) -> u32 {
        data.get("schema_version")
            .and_then(serde_json::Value::as_u64)
            .map_or(0, |v| u32::try_from(v).unwrap_or(u32::MAX))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod when_reading_the_schema_version {
        use super::*;

        #[test]
        fn should_read_a_normal_version() {
            let engine = MigrationEngine::new(1);
            let data = serde_json::json!({ "schema_version": 3 });
            assert_eq!(engine.get_version(&data), 3);
        }

        /// A version past u32 used to wrap to an arbitrary small number, so a
        /// corrupt file could be read as any version at all. It now saturates,
        /// which `migrate` rejects as a future version rather than silently
        /// migrating garbage from scratch.
        #[test]
        fn should_saturate_a_version_larger_than_u32() {
            let engine = MigrationEngine::new(1);
            let too_big = u64::from(u32::MAX) + 8;
            assert_eq!(too_big as u32, 7, "a wrapping cast would have yielded 7");

            let data = serde_json::json!({ "schema_version": too_big });
            assert_eq!(engine.get_version(&data), u32::MAX);

            let err = engine
                .migrate(data)
                .expect_err("an out-of-range version must not be migrated");
            assert!(err.to_string().contains("higher than target version"));
        }

        #[test]
        fn should_default_when_absent_or_not_a_number() {
            let engine = MigrationEngine::new(1);
            assert_eq!(engine.get_version(&serde_json::json!({})), 0);
            assert_eq!(
                engine.get_version(&serde_json::json!({ "schema_version": "three" })),
                0
            );
        }
    }

    use serde_json::json;

    struct TestMigration {
        from: u32,
        to: u32,
    }

    impl SchemaMigration for TestMigration {
        fn source_version(&self) -> u32 {
            self.from
        }
        fn to_version(&self) -> u32 {
            self.to
        }
        fn up(&self, mut data: Value) -> Result<Value> {
            if let Some(obj) = data.as_object_mut() {
                obj.insert(format!("v{}", self.to), json!(true));
            }
            Ok(data)
        }
    }

    mod when_migrating_schemas {
        use super::*;

        #[test]
        fn should_successfully_migrate_through_a_chain_of_sequential_steps() -> Result<()> {
            let mut engine = MigrationEngine::new(2);
            engine.register(Box::new(TestMigration { from: 0, to: 1 }));
            engine.register(Box::new(TestMigration { from: 1, to: 2 }));

            let data = json!({ "foo": "bar" });
            let result = engine.migrate(data)?;

            assert_eq!(result["schema_version"], 2);
            assert_eq!(result["v1"], true);
            assert_eq!(result["v2"], true);
            assert_eq!(result["foo"], "bar");

            Ok(())
        }

        #[test]
        fn should_treat_missing_schema_version_as_version_zero() -> Result<()> {
            let mut engine = MigrationEngine::new(1);
            engine.register(Box::new(TestMigration { from: 0, to: 1 }));

            let data = json!({ "foo": "bar" });
            let result = engine.migrate(data)?;

            assert_eq!(result["schema_version"], 1);
            Ok(())
        }

        #[test]
        fn should_reject_higher_future_schema_versions() {
            let engine = MigrationEngine::new(1);
            let data = json!({ "schema_version": 2 });
            let result = engine.migrate(data);

            assert!(result.is_err());
            assert!(
                result
                    .unwrap_err()
                    .to_string()
                    .contains("Unsupported future state")
            );
        }

        #[test]
        fn should_reject_circular_or_regressive_migrations() {
            let mut engine = MigrationEngine::new(2);
            engine.register(Box::new(TestMigration { from: 0, to: 1 }));

            struct LoopMigration;
            impl SchemaMigration for LoopMigration {
                fn source_version(&self) -> u32 {
                    1
                }
                fn to_version(&self) -> u32 {
                    1
                }
                fn up(&self, data: Value) -> Result<Value> {
                    Ok(data)
                }
            }
            engine.register(Box::new(LoopMigration));

            let data = json!({ "schema_version": 0 });
            let result = engine.migrate(data);

            assert!(result.is_err());
            assert!(
                result
                    .unwrap_err()
                    .to_string()
                    .contains("Circular or regressive migration detected")
            );
        }

        #[test]
        fn should_fail_when_a_migration_step_in_the_chain_is_missing() {
            let mut engine = MigrationEngine::new(2);
            engine.register(Box::new(TestMigration { from: 0, to: 1 }));
            // Missing 1 -> 2 migration

            let data = json!({ "schema_version": 0 });
            let result = engine.migrate(data);

            assert!(result.is_err());
            assert!(
                result
                    .unwrap_err()
                    .to_string()
                    .contains("No migration found for version 1")
            );
        }
    }
}
