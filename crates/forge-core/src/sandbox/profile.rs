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
        profile.push_str("(deny default)\n");
        profile.push_str("(import \"system.sb\")\n");
        profile.push_str("(allow process-fork)\n");
        profile.push_str("(allow process-exec*)\n");
        profile.push_str("(allow signal)\n");
        profile.push_str("(allow sysctl-read)\n\n");

        profile.push_str(";; --- Essential System Whitelist (Read-Only) ---\n");
        profile.push_str("(allow file-read* (subpath \"/usr/lib\"))\n");
        profile.push_str("(allow file-read* (subpath \"/usr/share\"))\n");
        profile.push_str("(allow file-read* (subpath \"/System/Library\"))\n");
        profile.push_str("(allow file-read* (subpath \"/var/db/dyld\"))\n");
        profile.push_str("(allow file-read* (subpath \"/private/var/db/dyld\"))\n");
        profile.push_str("(allow file-read* (subpath \"/etc\"))\n");
        profile.push_str("(allow file-read* (subpath \"/private/etc\"))\n");
        profile.push_str("(allow file-read* (subpath \"/dev\"))\n");
        profile.push_str("(allow file-read-metadata)\n\n");

        profile.push_str(";; --- Essential Binaries & Temp Space ---\n");
        profile.push_str("(allow file-read* file-write* (subpath \"/private/var/folders\"))\n");
        profile.push_str("(allow file-read* (subpath \"/usr/bin\"))\n");
        profile.push_str("(allow file-read* (subpath \"/bin\"))\n");
        profile.push_str("(allow file-read* (subpath \"/usr/sbin\"))\n");
        profile.push_str("(allow file-read* (subpath \"/sbin\"))\n\n");

        // 2. Deny reading system sensitive data (Explicitly re-enforce for safety)
        profile.push_str(";; 2. Deny reading system sensitive data\n");
        profile.push_str("(deny file-read* file-write*\n");
        profile.push_str("    (subpath \"/private/etc/master.passwd\")\n");
        profile.push_str("    (subpath \"/private/etc/shadow\")\n");
        profile.push_str("    (subpath \"/private/var/db/shadow\")\n");
        profile.push_str(")\n\n");

        // 3. HOME directory: Strict Whitelist for package manager caches
        if let Ok(home) = std::env::var("HOME") {
            let home_path = std::path::Path::new(&home);
            profile.push_str(";; 3. HOME directory Whitelist\n");

            // Basic read access to HOME for configuration discovery
            if let Some(s) = home_path.to_str() {
                profile.push_str(&format!("(allow file-read* (subpath \"{}\"))\n", s));
            }

            let allowed_home_dirs = vec![
                ".cargo",
                ".rustup",
                ".npm",
                ".nvm",
                ".gradle",
                ".m2",
                ".cache",
                ".bun",
                ".pyenv",
                ".poetry",
                ".gem",
                ".composer",
                ".nuget",
                ".gemini",
                ".antigravity",
                ".antigravitycli",
                ".antigravity-ide",
                ".local/share",
                ".local/state",
                "Library/Application Support/Antigravity",
                "Library/Caches",
                ".yarn",
            ];
            for dir in allowed_home_dirs {
                let p = home_path.join(dir);
                if let Some(s) = p.to_str() {
                    profile.push_str(&format!(
                        "(allow file-read* file-write* (subpath \"{}\"))\n",
                        s
                    ));
                }
            }

            // Deny sensitive dirs in HOME explicitly even if read is allowed above
            let sensitive_home_dirs = vec![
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
                "Documents",
                "Desktop",
                "Downloads",
                "Pictures",
            ];
            for dir in sensitive_home_dirs {
                let p = home_path.join(dir);
                if let Some(s) = p.to_str() {
                    profile.push_str(&format!(
                        "(deny file-read* file-write* (subpath \"{}\"))\n",
                        s
                    ));
                }
            }
            profile.push('\n');
        }

        // 4. Project access
        let project_str = project_root
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("Invalid project root encoding"))?;

        profile.push_str(";; 4. Project read/write access (Baseline for Registry/Runtime)\n");
        profile.push_str(&format!(
            "(allow file-read* (subpath \"{}\"))\n",
            project_str
        ));
        profile.push_str(&format!(
            "(allow file-write* (subpath \"{}/forge/registry\"))\n",
            project_str
        ));
        profile.push_str(&format!(
            "(allow file-write* (subpath \"{}/forge/_runtime\"))\n",
            project_str
        ));
        profile.push_str(&format!(
            "(allow file-write* (subpath \"{}/forge/archives\"))\n\n",
            project_str
        ));

        // 5. Privileged access (Optional refinements for personas)
        let persona_lower = persona_name.to_lowercase();
        let _is_privileged =
            persona_lower == "foreman" || persona_lower == "planner" || persona_lower == "analyst";

        // Baseline write access already granted above to prevent decapitation of MCP tools.
        // We can add persona-specific read/write if needed later.

        // 6. Technology Stack Whitelisting
        if let Some(stack) = _stack_config {
            profile.push_str(";; 6. Technology Stack Whitelisting\n");
            for dep in &stack.dependencies {
                // We don't know the exact path here without 'which',
                // but we've allowed /usr/bin and /bin above which covers most.
                // For custom paths, we might need a more dynamic way.
                profile.push_str(&format!(";; Allowed dependency: {}\n", dep.name));
            }
        }

        for bin in _extra_binaries {
            profile.push_str(&format!("(allow file-read* (literal \"{}\"))\n", bin));
        }
        profile.push('\n');

        // 7. Workspace write access
        let workspace_str = workspace_path
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("Invalid workspace path encoding"))?;
        profile.push_str(";; 7. Workspace write access\n");
        profile.push_str(&format!(
            "(allow file-read* file-write* (subpath \"{}\"))\n\n",
            workspace_str
        ));

        // 8. Network Whitelisting
        profile.push_str(";; 8. Network Whitelisting (Deny outbound except essential APIs and localhost, allow local bind/inbound)\n");
        profile.push_str("(deny network-outbound)\n");
        profile.push_str("(allow network-outbound (remote ip \"localhost:*\"))\n");
        profile.push_str("(allow network-outbound (remote ip \"*:53\"))\n");
        profile.push_str("(allow network-outbound (remote ip \"*:443\"))\n");

        // Explicitly allow known LLM API endpoints for robustness
        profile.push_str(
            "(allow network-outbound (remote host \"generativelanguage.googleapis.com\"))\n",
        );
        profile.push_str("(allow network-outbound (remote host \"api.openai.com\"))\n");
        profile.push_str("(allow network-outbound (remote host \"api.anthropic.com\"))\n");

        profile.push_str("(allow network-bind)\n");
        profile.push_str("(allow network-inbound)\n");

        Ok(profile)
    }
}
