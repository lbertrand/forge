pub fn list_tools() -> serde_json::Value {
    serde_json::json!({
        "tools": [
            {
                "name": "read_pulse",
                "description": "Get the transient operational state for a task (context, checkpoints, memory). Use (specification_id, blueprint_id, task_id) (defaults to task scope if omitted).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string", "description": "The specification ID of the task (defaults to current task scope if omitted)." },
                        "blueprint_id": { "type": "string", "description": "The blueprint ID of the task (defaults to current task scope if omitted)." },
                        "task_id": { "type": "string", "description": "The task ID (defaults to current task scope if omitted)." }
                    }
                }
            },
            {
                "name": "patch_pulse",
                "description": "Perform a granular partial update (Patch) on the pulse state",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string", "description": "The specification ID of the task (defaults to current task scope if omitted)." },
                        "blueprint_id": { "type": "string", "description": "The blueprint ID of the task (defaults to current task scope if omitted)." },
                        "task_id": { "type": "string", "description": "The task ID (defaults to current task scope if omitted)." },
                        "patch": {
                           "anyOf": [
                                { "type": "object" },
                                { "type": "array" }
                            ]
                        }
                    },
                    "required": ["patch"]
                }
            },
            {
                "name": "transition_pulse_phase",
                "description": "Transition the task pulse to a new high-level phase (e.g., IMPLEMENTATION -> INSPECTION_PENDING).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string", "description": "The specification ID of the task (defaults to current task scope if omitted)." },
                        "blueprint_id": { "type": "string", "description": "The blueprint ID of the task (defaults to current task scope if omitted)." },
                        "task_id": { "type": "string", "description": "The task ID (defaults to current task scope if omitted)." },
                        "from_phase": { "enum": ["IDLE", "IMPLEMENTATION", "INSPECTION_PENDING", "INSPECTION", "AUDIT_PENDING", "AUDIT", "REVIEW_PENDING", "REVIEW", "REWORK_REQUIRED", "PROPOSED"] },
                        "to_phase": { "enum": ["IDLE", "IMPLEMENTATION", "INSPECTION_PENDING", "INSPECTION", "AUDIT_PENDING", "AUDIT", "REVIEW_PENDING", "REVIEW", "REWORK_REQUIRED", "PROPOSED"] }
                    },
                    "required": ["from_phase", "to_phase"]
                }
            },
            {
                "name": "read_crisis",
                "description": "Read the crisis report for a task. Use (specification_id, blueprint_id, task_id) (defaults to task scope if omitted).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string", "description": "The specification ID of the task (defaults to current task scope if omitted)." },
                        "blueprint_id": { "type": "string", "description": "The blueprint ID of the task (defaults to current task scope if omitted)." },
                        "task_id": { "type": "string", "description": "The task ID (defaults to current task scope if omitted)." }
                    }
                }
            },
            {
                "name": "patch_crisis",
                "description": "Perform a granular partial update (Patch) on the crisis report",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string", "description": "The specification ID of the task (defaults to current task scope if omitted)." },
                        "blueprint_id": { "type": "string", "description": "The blueprint ID of the task (defaults to current task scope if omitted)." },
                        "task_id": { "type": "string", "description": "The task ID (defaults to current task scope if omitted)." },
                        "patch": {
                            "anyOf": [
                                { "type": "object" },
                                { "type": "array" }
                            ]
                        }
                    },
                    "required": ["patch"]
                }
            },
            {
                "name": "read_audit_log",
                "description": "Read and filter the facility audit log.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string", "description": "Filter by task specification ID." },
                        "blueprint_id": { "type": "string", "description": "Filter by task blueprint ID." },
                        "task_id": { "type": "string", "description": "Filter by task ID." },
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
                "description": "Read the findings log for a task. Use (specification_id, blueprint_id, task_id) (defaults to task scope if omitted).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string", "description": "The specification ID of the task (defaults to current task scope if omitted)." },
                        "blueprint_id": { "type": "string", "description": "The blueprint ID of the task (defaults to current task scope if omitted)." },
                        "task_id": { "type": "string", "description": "The task ID (defaults to current task scope if omitted)." }
                    }
                }
            },
            {
                "name": "append_finding",
                "description": "Atomically append a finding to the task's findings.log. Type: VERDICT|CHECKPOINT|LESSON|STATE_CHANGE.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string", "description": "The specification ID of the task (defaults to current task scope if omitted)." },
                        "blueprint_id": { "type": "string", "description": "The blueprint ID of the task (defaults to current task scope if omitted)." },
                        "task_id": { "type": "string", "description": "The task ID (defaults to current task scope if omitted)." },
                        "agent": { "enum": ["FOREMAN", "SMITH", "INSPECTOR", "AUDITOR", "ANALYST", "PLANNER", "CHIEF", "GOVERNOR", "INTEGRATOR"] },
                        "type": { "enum": ["VERDICT", "CHECKPOINT", "LESSON", "STATE_CHANGE"] },
                        "verdict": { "enum": ["PASS", "FAIL", "REWORK"] },
                        "details": { "type": "string" },
                        "data": { "type": "object" }
                    },
                    "required": ["type", "details"]
                }
            },
            {
                "name": "append_audit",
                "description": "Atomically append a custom audit entry to the task's audit.log.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string", "description": "The specification ID of the task (defaults to current task scope if omitted)." },
                        "blueprint_id": { "type": "string", "description": "The blueprint ID of the task (defaults to current task scope if omitted)." },
                        "task_id": { "type": "string", "description": "The task ID (defaults to current task scope if omitted)." },
                        "agent": { "enum": ["FOREMAN", "SMITH", "INSPECTOR", "AUDITOR", "ANALYST", "PLANNER", "CHIEF", "GOVERNOR", "INTEGRATOR"] },
                        "details": { "type": "string", "description": "The audit message." },
                        "type": { "type": "string", "default": "AUDIT" }
                    },
                    "required": ["details"]
                }
            }
        ]
    })
}
