use anyhow::Result;
use std::path::Path;

pub struct SandboxProfile;

impl SandboxProfile {
    pub fn generate(
        project_root: &Path,
        workspace_path: &Path,
        persona_name: &str,
        global_id: Option<&str>,
        _stack_config: Option<&crate::registry::TechnologyStack>,
        _extra_binaries: &[&str],
    ) -> Result<String> {
        let mut profile = String::new();
        profile.push_str("(version 1)\n");
        profile.push_str("(allow default)\n");
        profile.push_str("(import \"system.sb\")\n\n");

        let project_root_canonical = project_root
            .canonicalize()
            .unwrap_or_else(|_| project_root.to_path_buf());
        let workspace_path_canonical = workspace_path
            .canonicalize()
            .unwrap_or_else(|_| workspace_path.to_path_buf());

        let project_str = project_root_canonical
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("Invalid project root encoding"))?;
        let workspace_str = workspace_path_canonical
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("Invalid workspace path encoding"))?;

        profile.push_str(";; --- Broad Baseline Permissions ---\n");
        profile.push_str(&format!(
            "(allow file-read* file-write* file-lock (subpath \"{}\"))\n",
            workspace_str
        ));
        // Project-wide access is READ-ONLY by default, except for the workspace above.
        profile.push_str(&format!(
            "(allow file-read* file-lock (subpath \"{}\"))\n",
            project_str
        ));
        profile.push('\n');

        profile.push_str(";; --- Security Perimeter (Minimalist Blacklist) ---\n");

        // 1. Block Read/Write to Secrets and Credentials
        if let Ok(home) = std::env::var("HOME") {
            let home_path = std::path::Path::new(&home);

            // Explicitly deny writing to HOME by default for unprivileged agents (Whitelist-like behavior for HOME)
            let persona_lower = persona_name.to_lowercase();
            let is_privileged = persona_lower == "foreman"
                || persona_lower == "planner"
                || persona_lower == "analyst"
                || persona_lower == "integrator"
                || persona_lower == "governor";

            if !is_privileged {
                profile.push_str(&format!("(deny file-write* (subpath \"{}\"))\n", home));
            }

            // Re-allow writing to ANY hidden dot-directory in HOME (e.g. ~/.zig-cache, ~/.cache, ~/.cargo, ~/.npm, etc.)
            // LAST MATCH WINS: This appears AFTER the broad HOME deny, automatically allowing tools for any present or future language.
            let home_escaped = escape_regex(&home);
            profile.push_str(&format!(
                "(allow file-read* file-write* file-lock (regex #\"^{}/\\.\"))\n",
                home_escaped
            ));

            // Re-assert secrets deny AFTER the generic dot-directory regex so credentials are strictly blocked
            let secrets = vec![
                ".ssh",
                ".aws",
                ".gnupg",
                ".kube",
                ".azure",
                ".docker",
                ".npmrc",
                ".netrc",
                ".pypirc",
                ".git-credentials",
                ".config/gh",
                ".config/gcloud",
            ];
            for dir in secrets {
                let p = home_path.join(dir);
                if let Some(s) = p.to_str() {
                    profile.push_str(&format!(
                        "(deny file-read* file-write* (subpath \"{}\"))\n",
                        s
                    ));
                }
            }
        }
        profile.push('\n');

        // 2. Block System Writes
        profile.push_str(";; 2. Block System Writes\n");
        let sys_paths = vec![
            "/System",
            "/usr",
            "/bin",
            "/sbin",
            "/Library",
            "/private/etc",
            "/private/var/db",
            "/tmp",
            "/var/tmp",
            "/private/tmp",
            "/private/var/tmp",
        ];
        for path in sys_paths {
            profile.push_str(&format!("(deny file-write* (subpath \"{}\"))\n", path));
        }
        profile.push('\n');

        // 3. Selective Home Protection (Personal Documents & Sensitive Directories)
        profile.push_str(";; 3. Selective Home Protection (Personal Folders)\n");
        if let Ok(home) = std::env::var("HOME") {
            let home_path = std::path::Path::new(&home);
            let sensitive = vec![
                "Documents",
                "Downloads",
                "Desktop",
                "Pictures",
                "Movies",
                "Music",
                "Library/Keychains",
                "Library/Application Support",
            ];
            for dir in sensitive {
                let p = home_path.join(dir);
                if let Some(s) = p.to_str() {
                    profile.push_str(&format!("(deny file-write* (subpath \"{}\"))\n", s));
                }
            }
        }
        profile.push('\n');

        // 5. Project RBAC (Write Protection for unprivileged agents)
        profile.push_str(";; 5. Project Registry/Internals Protection (RBAC)\n");

        let persona_lower = persona_name.to_lowercase();
        let is_privileged = persona_lower == "foreman"
            || persona_lower == "planner"
            || persona_lower == "analyst"
            || persona_lower == "integrator"
            || persona_lower == "governor";

        if !is_privileged {
            // Unprivileged agents cannot write to registry or archives
            profile.push_str(&format!(
                "(deny file-write* (subpath \"{}/forge/registry\"))\n",
                project_str
            ));
            profile.push_str(&format!(
                "(deny file-write* (subpath \"{}/forge/_runtime\"))\n",
                project_str
            ));
            profile.push_str(&format!(
                "(deny file-write* (subpath \"{}/forge/archives\"))\n",
                project_str
            ));
            profile.push('\n');

            // 6. Specific Task Permissions (Re-allow paths denied by Section 5)
            profile.push_str(";; 6. Specific Task Permissions\n");
            if let Some(gid) = global_id {
                profile.push_str(&format!(
                    "(allow file-write* (subpath \"{}/forge/_runtime/workspaces/{}\"))\n",
                    project_str, gid
                ));
                profile.push_str(&format!(
                    "(allow file-write* (subpath \"{}/forge/_runtime/tasks/{}\"))\n",
                    project_str, gid
                ));
                // Allow writing to the main git database and administrative area for this specific task
                profile.push_str(&format!(
                    "(allow file-write* file-lock (subpath \"{}/.git\"))\n",
                    project_str
                ));
            }
        }

        // 7. Network Restriction
        profile.push_str("\n;; 7. Network Restriction\n");
        profile.push_str("(deny network-outbound)\n");
        profile.push_str("(allow network-outbound (remote ip \"localhost:*\"))\n");
        profile.push_str("(allow network-outbound (remote ip \"*:53\"))\n");
        profile.push_str("(allow network-outbound (remote ip \"*:443\"))\n");
        profile.push_str("(allow network-bind)\n");
        profile.push_str("(allow network-inbound)\n");
        profile.push_str("(allow network-inbound (local ip \"localhost:*\"))\n");

        // --- Essential System Plumbing (Restored) ---
        profile.push_str(";; --- Essential System Plumbing ---\n");
        profile.push_str("(allow network-outbound (literal \"/private/var/run/mDNSResponder\"))\n");
        profile.push_str("(allow network-outbound (literal \"/private/var/run/syslog\"))\n");
        profile.push_str("(allow mach-lookup (global-name \"com.apple.SystemConfiguration.DNSConfiguration\"))\n");
        profile.push_str("(allow mach-lookup (global-name \"com.apple.SecurityServer\"))\n");
        profile.push_str("(allow system-socket)\n\n");

        profile.push_str(
            ";; --- Antigravity CLI Tool Support (~/.gemini, ~/.antigravity, Homebrew) ---\n",
        );
        profile.push_str("(allow file-read* (subpath \"/usr/local\"))\n");
        profile.push_str("(allow file-read* (subpath \"/opt/homebrew\"))\n");
        if let Ok(home) = std::env::var("HOME") {
            profile.push_str(&format!(
                "(allow file-read* file-write* (subpath \"{}/.gemini\"))\n",
                home
            ));
            profile.push_str(&format!(
                "(allow file-read* file-write* (subpath \"{}/.antigravity\"))\n",
                home
            ));
        }

        Ok(profile)
    }
}

fn escape_regex(s: &str) -> String {
    let mut escaped = String::with_capacity(s.len() * 2);
    for c in s.chars() {
        match c {
            '.' | '+' | '*' | '?' | '^' | '$' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '\\' => {
                escaped.push('\\');
                escaped.push(c);
            }
            _ => escaped.push(c),
        }
    }
    escaped
}
