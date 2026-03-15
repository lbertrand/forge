pub const AGENTS: &[(&str, &str)] = &[
    (
        "analyst.md",
        include_str!("../../../../forge/assets/agents/analyst.md"),
    ),
    (
        "auditor.md",
        include_str!("../../../../forge/assets/agents/auditor.md"),
    ),
    (
        "chief.md",
        include_str!("../../../../forge/assets/agents/chief.md"),
    ),
    (
        "foreman.md",
        include_str!("../../../../forge/assets/agents/foreman.md"),
    ),
    (
        "inspector.md",
        include_str!("../../../../forge/assets/agents/inspector.md"),
    ),
    (
        "planner.md",
        include_str!("../../../../forge/assets/agents/planner.md"),
    ),
    (
        "smith.md",
        include_str!("../../../../forge/assets/agents/smith.md"),
    ),
];

pub const CORE_ASSETS: &[(&str, &str)] = &[
    (
        "forge/protocol.md",
        include_str!("../../../../forge/protocol.md"),
    ),
    ("GEMINI.md", include_str!("../../../../GEMINI.md")),
    (
        ".gitignore",
        include_str!("../../../../forge/templates/gitignore.template"),
    ),
];

pub const TEMPLATES: &[(&str, &str)] = &[
    (
        "forge/templates/vision.md.template",
        include_str!("../../../../forge/templates/vision.md.template"),
    ),
    (
        "forge/templates/specification.md.template",
        include_str!("../../../../forge/templates/specification.md.template"),
    ),
    (
        "forge/templates/blueprint.md.template",
        include_str!("../../../../forge/templates/blueprint.md.template"),
    ),
    (
        "forge/templates/task.json.template",
        include_str!("../../../../forge/templates/task.json.template"),
    ),
];
