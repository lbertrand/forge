async fn spawn_agent(
    project_root: &Path,
    workspace_path: &Path,
    task_id: &str,
    recipe: &str,
    extra_instruction: Option<&str>,
) -> Result<()> {
    let recipe_path = project_root.join(format!(".goose/recipes/{}.yaml", recipe));
    let base_instruction = match recipe {
        "foreman" => format!("You are the Foreman for task {}. Coordinate the technical swarm.", task_id),
        "chief" => format!("You are the Chief for task {}. Perform the final Quality Gate.", task_id),
        "planner" => format!("You are the Planner for task {}. Analyze blockers.", task_id),
        _ => format!("Execute instructions for {} on task {}", recipe, task_id),
    };

    let instruction = if let Some(extra) = extra_instruction { format!("{}

{}", base_instruction, extra) } else { base_instruction };
    let contract_header = format!("Task: {}
Workspace: {}

", task_id, workspace_path.display());
    let full_instruction = format!("{}{}", contract_header, instruction);

    // Resolve the furnace executable path (relative to the current forge-cli exe)
    let furnace_exe_abs = if let Ok(mut exe) = std::env::current_exe() {
        exe.set_file_name("the-furnace");
        if exe.exists() {
            std::fs::canonicalize(exe).ok()
        } else {
            // Fallback for tests or unconventional installs: search in PATH
            Some(PathBuf::from("the-furnace"))
        }
    } else {
        Some(PathBuf::from("the-furnace"))
    };

    let extension_arg = if let Some(path) = furnace_exe_abs {
        format!("{} --stdio", path.to_string_lossy())
    } else {
        "the-furnace --stdio".to_string()
    };

    let log_path = workspace_path.join(format!("agent_{}_{}.log", recipe, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()));
    let log_file = std::fs::File::create(&log_path)?;

    let mut child = Command::new("goose")
        .arg("run")
        .arg("--recipe").arg(recipe_path)
        .arg("--with-extension").arg(extension_arg)
        .arg("--max-turns").arg("30")
        .arg("--max-tool-repetitions").arg("5")
        .arg("--no-session")
        .current_dir(workspace_path)
        .stdin(std::process::Stdio::piped())
        .stdout(log_file.try_clone()?)
        .stderr(log_file)
        .spawn()?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(full_instruction.as_bytes())?;
    }

    let status = child.wait()?;
    if status.success() { Ok(()) } else { Err(anyhow!("{} subagent exited with status: {}", recipe, status)) }
}
