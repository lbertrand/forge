pub fn list_tools() -> serde_json::Value {
    serde_json::json!({
        "tools": [
            {
                "name": "sync_facility",
                "description": "Synchronize entire facility registry",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "read_pulse",
                "description": "Get the transient operational state for a task (context, checkpoints, memory). Use gid (e.g., S0001-B001-T01).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "gid": { "type": "string" }
                    },
                    "required": ["gid"]
                }
            },
            {
                "name": "patch_pulse",
                "description": "Perform a granular partial update (Patch) on the pulse state",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "gid": { "type": "string" },
                        "patch": {
                           "anyOf": [
                                { "type": "object" },
                                { "type": "array" }
                            ]
                        }
                    },
                    "required": ["gid", "patch"]
                }
            },
            {
                "name": "transition_pulse_phase",
                "description": "Transition the task pulse to a new high-level phase (e.g., IMPLEMENTATION -> INSPECTION_PENDING).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "gid": { "type": "string" },
                        "from_phase": { "enum": ["IDLE", "IMPLEMENTATION", "INSPECTION_PENDING", "INSPECTION", "AUDIT_PENDING", "AUDIT", "REVIEW_PENDING", "REVIEW", "REWORK_REQUIRED", "PROPOSED"] },
                        "to_phase": { "enum": ["IDLE", "IMPLEMENTATION", "INSPECTION_PENDING", "INSPECTION", "AUDIT_PENDING", "AUDIT", "REVIEW_PENDING", "REVIEW", "REWORK_REQUIRED", "PROPOSED"] }
                    },
                    "required": ["gid", "from_phase", "to_phase"]
                }
            },
            {
                "name": "read_crisis",
                "description": "Read the crisis report for a task. Use gid (e.g., S0001-B001-T01).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "gid": { "type": "string" }
                    },
                    "required": ["gid"]
                }
            },
            {
                "name": "patch_crisis",
                "description": "Perform a granular partial update (Patch) on the crisis report",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "gid": { "type": "string" },
                        "patch": {
                            "anyOf": [
                                { "type": "object" },
                                { "type": "array" }
                            ]
                        }
                    },
                    "required": ["gid", "patch"]
                }
            },
            {
                "name": "read_audit_log",
                "description": "Read and filter the facility audit log. Filtering by gid or agent is recommended.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "gid": { "type": "string", "description": "Filter by task global ID (e.g., S0001-B001-T01)." },
                        "agent": {
                            "enum": ["FOREMAN", "SMITH", "INSPECTOR", "AUDITOR", "ANALYST", "PLANNER", "CHIEF", "GOVERNOR", "INTEGRATOR"],
                            "description": "Filter by the agent role that performed the action."
                        },
                        "since_secs": { "type": "integer", "description": "Filter entries since this unix timestamp (seconds)." }
                    }
                }
            },
            {
                "name": "read_findings",
                "description": "Read the findings log for a task. Use gid (e.g., S0001-B001-T01).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "gid": { "type": "string", "description": "The global ID of the task (e.g., S0001-B001-T01)." }
                    },
                    "required": ["gid"]
                }
            },
            {
                "name": "append_finding",
                "description": "Atomically append a finding to the task's findings.log. Type: VERDICT|CHECKPOINT|LESSON|STATE_CHANGE.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "gid": { "type": "string" },
                        "agent": { "enum": ["FOREMAN", "SMITH", "INSPECTOR", "AUDITOR", "ANALYST", "PLANNER", "CHIEF", "GOVERNOR", "INTEGRATOR"] },
                        "type": { "enum": ["VERDICT", "CHECKPOINT", "LESSON", "STATE_CHANGE"] },
                        "verdict": { "enum": ["PASS", "FAIL", "REWORK"] },
                        "details": { "type": "string" },
                        "data": { "type": "object" }
                    },
                    "required": ["gid", "type", "details"]
                }
            },
            {
                "name": "append_audit",
                "description": "Atomically append a custom audit entry to the task's audit.log.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "gid": { "type": "string", "description": "The task global ID." },
                        "agent": { "enum": ["FOREMAN", "SMITH", "INSPECTOR", "AUDITOR", "ANALYST", "PLANNER", "CHIEF", "GOVERNOR", "INTEGRATOR"] },
                        "details": { "type": "string", "description": "The audit message." },
                        "type": { "type": "string", "default": "AUDIT" }
                    },
                    "required": ["gid", "details"]
                }
            }
        ]
    })
}
