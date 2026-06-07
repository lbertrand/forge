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

        profile.push_str(";; --- Security Perimeter (Hybrid Strategy) ---\n");
        profile.push_str(";; Essential system plumbing is allowed by default to prevent hangs.\n");
        profile.push_str(";; We explicitly deny access to sensitive areas and enforce RBAC.\n\n");

        // 1. Protect System Integrity
        profile.push_str(";; 1. Protect System Integrity\n");
        profile.push_str("(deny file-write*\n");
        profile.push_str("    (subpath \"/System\")\n");
        profile.push_str("    (subpath \"/usr\")\n");
        profile.push_str("    (subpath \"/bin\")\n");
        profile.push_str("    (subpath \"/sbin\")\n");
        profile.push_str("    (subpath \"/Library\")\n");
        profile.push_str("    (subpath \"/private/etc\")\n");
        profile.push_str("    (subpath \"/private/var/db\")\n");
        profile.push_str("    (subpath \"/tmp\")\n");
        profile.push_str("    (subpath \"/var/tmp\")\n");
        profile.push_str("    (subpath \"/private/tmp\")\n");
        profile.push_str("    (subpath \"/private/var/tmp\")\n");
        profile.push_str(")\n\n");

        // 2. System Whitelist for Homebrew & Runtimes
        profile.push_str(";; 2. System Whitelist (Read/Exec for Runtimes)\n");
        profile.push_str("(allow file-read* (subpath \"/usr/local\"))\n");
        profile.push_str("(allow file-read* (subpath \"/opt/homebrew\"))\n");
        profile.push_str("(allow file-read-metadata (subpath \"/\"))\n\n");

        // 3. Protect User Data
        if let Ok(home) = std::env::var("HOME") {
            let home_path = std::path::Path::new(&home);
            if let Some(home_str) = home_path.to_str() {
                profile.push_str(";; 3. Protect User Data (Sensitive Denials)\n");

                // 3.1 Prevent Reading Sensitive Data (Always deny both read and write)
                let sensitive_home_dirs = vec![
                    ".ssh", ".aws", ".gnupg", ".kube", ".azure", ".docker", ".npmrc", ".netrc",
                    ".pypirc", ".git-credentials", "Documents", "Desktop", "Downloads", "Pictures"
                ];
                for dir in sensitive_home_dirs {
                    let p = home_path.join(dir);
                    if let Some(s) = p.to_str() {
                        profile.push_str(&format!("(deny file-read* file-write* (subpath \"{}\"))\n", s));
                    }
                }
                profile.push_str("\n");

                // 3.2 Allow Tool Access (Implicit read via allow default, explicit for clarity)
                let tool_dirs = vec![
                    ".cargo", ".rustup", ".npm", ".nvm", ".gradle", ".m2", ".cache", ".bun",
                    ".pyenv", ".poetry", ".gem", ".composer", ".nuget", ".gemini", ".antigravity",
                    ".antigravitycli", ".antigravity-ide", ".local/share", ".local/state",
                    "Library/Application Support/Antigravity", "Library/Caches", ".yarn"
                ];
                for dir in tool_dirs {
                    let p = home_path.join(dir);
                    if let Some(s) = p.to_str() {
                        profile.push_str(&format!("(allow file-read* file-write* (subpath \"{}\"))\n", s));
                    }
                }
                
                // Explicitly protect the rest of HOME from writes
                profile.push_str(&format!("(deny file-write* (subpath \"{}\"))\n", home_str));
            }
        }
        profile.push_str("\n");

        // 4. Deny reading system sensitive data
        profile.push_str(";; 4. Deny reading system sensitive data\n");
        profile.push_str("(deny file-read* file-write*\n");
        profile.push_str("    (subpath \"/private/etc/master.passwd\")\n");
        profile.push_str("    (subpath \"/private/etc/shadow\")\n");
        profile.push_str("    (subpath \"/private/var/db/shadow\")\n");
        profile.push_str(")\n\n");

        // 5. Execution Restrictions (RE-01)
        profile.push_str(";; 5. Execution Restrictions\n");
        profile.push_str("(deny process-exec*\n");
        profile.push_str("    (subpath \"/tmp\")\n");
        profile.push_str("    (subpath \"/var/tmp\")\n");
        profile.push_str(")\n\n");

        // 6. Project Registry/Internals Protection
        let project_str = project_root
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("Invalid project root encoding"))?;
        
        profile.push_str(";; 6. Deny direct access to Project Registry and Internals\n");
        let persona_lower = persona_name.to_lowercase();
        let is_privileged = persona_lower == "foreman" || persona_lower == "planner" || persona_lower == "analyst";

        if is_privileged {
            // Privileged agents have full access
            profile.push_str(&format!("(allow file-read* file-write* (subpath \"{}/forge/registry\"))\n", project_str));
            profile.push_str(&format!("(allow file-read* file-write* (subpath \"{}/forge/_runtime\"))\n", project_str));
        } else {
            // Unprivileged agents: Read registry but deny writes
            profile.push_str(&format!("(deny file-write* (subpath \"{}/forge/registry\"))\n", project_str));
            profile.push_str(&format!("(deny file-write* (subpath \"{}/forge/_runtime\"))\n", project_str));
            
            // Allow writes only to their specific task workspace
            if let Some(gid) = global_id {
                profile.push_str(&format!("(allow file-read* file-write* (subpath \"{}/forge/_runtime/workspaces/{}\"))\n", project_str, gid));
            }
        }
        profile.push_str(&format!("(deny file-write* (subpath \"{}/forge/archives\"))\n", project_str));

        // 7. Workspace write access (Final Baseline override)
        let workspace_str = workspace_path
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("Invalid workspace path encoding"))?;
        profile.push_str("\n;; 7. Workspace write access\n");
        profile.push_str(&format!("(allow file-read* file-write* (subpath \"{}\"))\n\n", workspace_str));

        // 8. Network Whitelisting
        profile.push_str(";; 8. Network Whitelisting\n");
        profile.push_str("(deny network-outbound)\n");
        profile.push_str("(allow network-outbound (remote ip \"localhost:*\"))\n");
        profile.push_str("(allow network-outbound (remote ip \"*:53\"))\n");
        profile.push_str("(allow network-outbound (remote ip \"*:443\"))\n");
        profile.push_str("(allow network-bind)\n");
        profile.push_str("(allow network-inbound)\n");

        Ok(profile)
    }
}
