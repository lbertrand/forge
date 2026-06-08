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

        let project_str = project_root
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("Invalid project root encoding"))?;
        let workspace_str = workspace_path
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("Invalid workspace path encoding"))?;

        profile.push_str(";; --- Broad Baseline Permissions ---\n");
        profile.push_str(
            ";; Broad allows MUST come before specific denies for last-match-wins to work.\n",
        );
        profile.push_str(&format!(
            "(allow file-read* file-write* file-lock (subpath \"{}\"))\n",
            workspace_str
        ));
        profile.push_str(&format!(
            "(allow file-read* file-write* file-lock (subpath \"{}\"))\n",
            project_str
        ));
        profile.push('\n');

        profile.push_str(";; --- Security Perimeter (Minimalist Blacklist) ---\n");
        profile.push_str(
            ";; Start with broad allows above, then explicitly block sensitive areas.\n\n",
        );

        // 1. Block Read/Write to Secrets
        profile.push_str(";; 1. Block Secrets\n");
        if let Ok(home) = std::env::var("HOME") {
            let home_path = std::path::Path::new(&home);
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

        // 3. Selective Home Protection (RE-11)
        // Instead of denying all of HOME, we deny specific sensitive user folders if they exist
        // to avoid "operation not permitted" on the workspace if it's in a subfolder of HOME.
        profile.push_str(";; 3. Selective Home Protection\n");
        if let Ok(home) = std::env::var("HOME") {
            let home_path = std::path::Path::new(&home);
            let sensitive = vec![
                "Documents",
                "Downloads",
                "Desktop",
                "Pictures",
                "Movies",
                "Music",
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
        profile.push_str(";; Specific denies MUST come after broad allows for last-match-wins.\n");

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

        profile.push_str(";; --- Legacy Tool Support (Homebrew/Gemini) ---\n");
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
