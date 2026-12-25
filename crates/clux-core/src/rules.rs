//! Rule evaluation for libraries and arguments.
//!
//! Rules follow Mojang's semantics: when no rule matches, the subject is
//! disallowed; otherwise the last matching rule decides. A rule matches when
//! all of its `os` and `features` conditions match the current context.

use std::collections::HashMap;
use std::sync::OnceLock;

use regex::Regex;

use crate::version::{Rule, RuleAction};

/// The environment a rule is evaluated against.
#[derive(Debug, Clone)]
pub struct RuleContext {
    /// `windows`, `osx` or `linux` (Mojang's names).
    pub os_name: String,
    /// `x86`, `x86_64` or `arm64`.
    pub os_arch: String,
    /// OS version string such as `10.0.19045`.
    pub os_version: String,
    /// Optional launcher features (e.g. `has_custom_resolution`).
    pub features: HashMap<String, bool>,
}

impl RuleContext {
    /// Context for the machine running the launcher.
    pub fn host() -> Self {
        let os_name = match std::env::consts::OS {
            "macos" => "osx",
            other => other,
        };
        let os_arch = match std::env::consts::ARCH {
            "x86" => "x86",
            "aarch64" => "arm64",
            other => other,
        };
        Self {
            os_name: os_name.to_string(),
            os_arch: os_arch.to_string(),
            os_version: detect_os_version(),
            features: HashMap::new(),
        }
    }

    /// Deterministic Windows x64 context, handy for tests.
    pub fn windows_x64() -> Self {
        Self {
            os_name: "windows".to_string(),
            os_arch: "x86_64".to_string(),
            os_version: "10.0.19045".to_string(),
            features: HashMap::new(),
        }
    }

    pub fn with_feature(mut self, name: &str, enabled: bool) -> Self {
        self.features.insert(name.to_string(), enabled);
        self
    }

    pub fn with_features(mut self, features: &[(&str, bool)]) -> Self {
        for (name, enabled) in features {
            self.features.insert((*name).to_string(), *enabled);
        }
        self
    }
}

/// Evaluates a rule list. `None` or an empty list means "allowed".
pub fn rules_allow(rules: Option<&[Rule]>, ctx: &RuleContext) -> bool {
    let Some(rules) = rules else {
        return true;
    };
    if rules.is_empty() {
        return true;
    }

    let mut allowed = false;
    for rule in rules {
        if rule_matches(rule, ctx) {
            allowed = !matches!(rule.action, RuleAction::Deny | RuleAction::Disallow);
        }
    }
    allowed
}

fn rule_matches(rule: &Rule, ctx: &RuleContext) -> bool {
    if let Some(os) = &rule.os {
        if let Some(name) = &os.name {
            if !name.eq_ignore_ascii_case(&ctx.os_name) {
                return false;
            }
        }
        if let Some(arch) = &os.arch {
            if !arch.eq_ignore_ascii_case(&ctx.os_arch) {
                return false;
            }
        }
        if let Some(version) = &os.version {
            match Regex::new(version) {
                Ok(regex) => {
                    if !regex.is_match(&ctx.os_version) {
                        return false;
                    }
                }
                Err(_) => return false,
            }
        }
    }

    if let Some(features) = &rule.features {
        for (name, expected) in features {
            let actual = ctx.features.get(name).copied().unwrap_or(false);
            if actual != *expected {
                return false;
            }
        }
    }

    true
}

/// Detect the Windows version string (e.g. `10.0.19045`).
///
/// `CLUX_OS_VERSION` overrides detection. On non-Windows targets the value is
/// only informational because Clux targets Windows.
pub fn detect_os_version() -> String {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(detect_os_version_uncached).clone()
}

fn detect_os_version_uncached() -> String {
    if let Ok(overridden) = std::env::var("CLUX_OS_VERSION") {
        let trimmed = overridden.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

    #[cfg(windows)]
    {
        use std::process::Command;
        if let Ok(output) = Command::new("cmd").args(["/C", "ver"]).output() {
            let text = String::from_utf8_lossy(&output.stdout);
            if let Ok(regex) = Regex::new(r"(\d+\.\d+\.\d+(?:\.\d+)?)") {
                if let Some(captures) = regex.captures(&text) {
                    if let Some(version) = captures.get(1) {
                        return version.as_str().to_string();
                    }
                }
            }
        }
        "10.0.19045".to_string()
    }
    #[cfg(not(windows))]
    {
        "10.0.19045".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::version::OsRule;

    fn os_rule(action: RuleAction, name: Option<&str>, arch: Option<&str>) -> Rule {
        Rule {
            action,
            os: Some(OsRule {
                name: name.map(str::to_string),
                arch: arch.map(str::to_string),
                version: None,
            }),
            features: None,
        }
    }

    #[test]
    fn legacy_rules_accept_disallow_as_deny() {
        let raw = r#"[{"action": "allow"}, {"action": "disallow", "os": {"name": "osx"}}]"#;
        let rules: Vec<Rule> = serde_json::from_str(raw).unwrap();
        assert!(rules_allow(Some(&rules), &RuleContext::windows_x64()));
        let raw = r#"[{"action": "allow", "os": {"name": "windows"}}, {"action": "disallow", "os": {"name": "windows"}}]"#;
        let rules: Vec<Rule> = serde_json::from_str(raw).unwrap();
        assert!(!rules_allow(Some(&rules), &RuleContext::windows_x64()));
    }

    #[test]
    fn no_rules_allows() {
        assert!(rules_allow(None, &RuleContext::windows_x64()));
        assert!(rules_allow(Some(&[]), &RuleContext::windows_x64()));
    }

    #[test]
    fn selects_windows_only_library() {
        let ctx = RuleContext::windows_x64();
        let windows = vec![os_rule(RuleAction::Allow, Some("windows"), None)];
        let linux = vec![os_rule(RuleAction::Allow, Some("linux"), None)];
        assert!(rules_allow(Some(&windows), &ctx));
        assert!(!rules_allow(Some(&linux), &ctx));
    }

    #[test]
    fn deny_rule_after_allow_wins() {
        let ctx = RuleContext::windows_x64().with_feature("is_demo_user", false);
        let rules = vec![
            os_rule(RuleAction::Allow, Some("windows"), None),
            Rule {
                action: RuleAction::Deny,
                os: None,
                features: Some(HashMap::from([("is_demo_user".to_string(), true)])),
            },
        ];
        assert!(rules_allow(Some(&rules), &ctx));

        let demo_ctx = RuleContext::windows_x64().with_feature("is_demo_user", true);
        assert!(!rules_allow(Some(&rules), &demo_ctx));
    }

    #[test]
    fn feature_rule_requires_true_value() {
        let rules = vec![Rule {
            action: RuleAction::Allow,
            os: None,
            features: Some(HashMap::from([(
                "has_custom_resolution".to_string(),
                true,
            )])),
        }];
        let off = RuleContext::windows_x64();
        let on = RuleContext::windows_x64().with_feature("has_custom_resolution", true);
        assert!(!rules_allow(Some(&rules), &off));
        assert!(rules_allow(Some(&rules), &on));
    }

    #[test]
    fn arch_and_version_filters() {
        let ctx = RuleContext {
            os_name: "windows".into(),
            os_arch: "x86_64".into(),
            os_version: "10.0.19045".into(),
            features: HashMap::new(),
        };
        let x86_rule = vec![Rule {
            action: RuleAction::Allow,
            os: Some(OsRule {
                name: None,
                arch: Some("x86".into()),
                version: None,
            }),
            features: None,
        }];
        assert!(!rules_allow(Some(&x86_rule), &ctx));

        let version_rule = vec![Rule {
            action: RuleAction::Allow,
            os: Some(OsRule {
                name: Some("windows".into()),
                arch: None,
                version: Some(r"^10\.0".into()),
            }),
            features: None,
        }];
        assert!(rules_allow(Some(&version_rule), &ctx));
    }
}
