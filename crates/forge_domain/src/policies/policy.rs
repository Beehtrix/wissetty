use std::fmt::{Display, Formatter};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::operation::PermissionOperation;
use super::rule::Rule;
use super::types::Permission;

/// Policy definitions with logical operators
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
#[serde(rename_all = "camelCase")]
pub enum Policy {
    /// Simple policy with permission and rule
    Simple { permission: Permission, rule: Rule },
    /// Logical AND of two policies
    All { all: Vec<Policy> },
    /// Logical OR of two policies
    Any { any: Vec<Policy> },
    /// Logical NOT of a policy
    Not { not: Box<Policy> },
}

impl Policy {
    /// Evaluate a policy against an operation
    ///
    /// A command is not allowed because of a wildcard that also covers another
    /// command, such as `git *` for `git status; rm -rf .`. Only the result
    /// `Allow` is checked again for this, so `Deny` and `Confirm` keep applying
    /// to such commands.
    pub fn eval(&self, operation: &PermissionOperation) -> Option<Permission> {
        match self.eval_with(&|rule| rule.matches(operation)) {
            Some(Permission::Allow) => self.eval_with(&|rule| {
                rule.matches(operation) && !rule.may_cover_other_commands(operation)
            }),
            permission => permission,
        }
    }

    /// Evaluates a policy with `matches` deciding which rules apply.
    fn eval_with(&self, matches: &impl Fn(&Rule) -> bool) -> Option<Permission> {
        match self {
            Policy::Simple { permission, rule } => {
                let rule_matches = matches(rule);
                if rule_matches {
                    Some(permission.clone())
                } else {
                    // Rule doesn't match, so this policy doesn't apply
                    None
                }
            }
            Policy::All { all: and } => {
                // Every policy must apply. A single one that doesn't match
                // means the group doesn't apply, so that later policies decide.
                let permissions: Option<Vec<_>> =
                    and.iter().map(|policy| policy.eval_with(matches)).collect();
                permissions?
                    .into_iter()
                    .max_by_key(Permission::restrictiveness)
            }
            Policy::Any { any: or } => {
                let permissions: Vec<_> =
                    or.iter().map(|policy| policy.eval_with(matches)).collect();
                // For OR, return the first matching permission
                permissions
                    .into_iter()
                    .find(|permission| permission.is_some())
                    .flatten()
            }
            Policy::Not { not } => {
                let inner_permission = not.eval_with(matches);
                // For NOT, invert the logic - if inner policy denies, we allow,
                // and vice versa
                match inner_permission {
                    Some(permission) => {
                        let inverted_permission = match permission {
                            Permission::Deny => Permission::Allow,
                            Permission::Allow => Permission::Deny,
                            Permission::Confirm => Permission::Deny,
                        };
                        Some(inverted_permission)
                    }
                    None => None,
                }
            }
        }
    }

    /// Find all rules that match the given operation
    pub fn find_rules(&self, operation: &PermissionOperation) -> Vec<&Rule> {
        let mut rules = Vec::new();
        self.collect_matching_rules(operation, &mut rules);
        rules
    }

    /// Recursively collect all matching rules
    fn collect_matching_rules<'a>(
        &'a self,
        operation: &PermissionOperation,
        rules: &mut Vec<&'a Rule>,
    ) {
        match self {
            Policy::Simple { permission: _, rule } => {
                if rule.matches(operation) {
                    rules.push(rule);
                }
            }
            Policy::All { all: and } => {
                for policy in and {
                    policy.collect_matching_rules(operation, rules);
                }
            }
            Policy::Any { any: or } => {
                for policy in or {
                    policy.collect_matching_rules(operation, rules);
                }
            }
            Policy::Not { not } => {
                not.collect_matching_rules(operation, rules);
            }
        }
    }

    /// Get the permission for this policy if it's a simple policy
    pub fn permission(&self) -> Option<&Permission> {
        match self {
            Policy::Simple { permission, rule: _ } => Some(permission),
            _ => None,
        }
    }
}

impl Display for Policy {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Policy::Simple { permission, rule } => {
                write!(f, "{permission} {rule}")
            }
            Policy::All { all: and } => {
                let policies: Vec<String> = and.iter().map(|p| p.to_string()).collect();
                write!(f, "({})", policies.join(" AND "))
            }
            Policy::Any { any: or } => {
                let policies: Vec<String> = or.iter().map(|p| p.to_string()).collect();
                write!(f, "({})", policies.join(" OR "))
            }
            Policy::Not { not } => {
                write!(f, "NOT ({not})")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use pretty_assertions::assert_eq;

    use super::*;
    use crate::{ExecuteRule, WriteRule};

    fn fixture_write_operation() -> PermissionOperation {
        PermissionOperation::Write {
            path: PathBuf::from("src/main.rs"),
            cwd: PathBuf::from("/test/cwd"),
            message: "Create/overwrite file: src/main.rs".to_string(),
        }
    }

    fn fixture_simple_write_policy() -> Policy {
        Policy::Simple {
            permission: Permission::Allow,
            rule: Rule::Write(WriteRule { write: "src/**/*.rs".to_string(), dir: None }),
        }
    }

    fn fixture_execute_policy(permission: Permission, command: &str) -> Policy {
        Policy::Simple {
            permission,
            rule: Rule::Execute(ExecuteRule { command: command.to_string(), dir: None }),
        }
    }

    fn fixture_execute_operation(command: &str) -> PermissionOperation {
        PermissionOperation::Execute {
            command: command.to_string(),
            cwd: PathBuf::from("/test/cwd"),
        }
    }

    #[test]
    fn test_policy_eval_allow_with_wildcard_does_not_cover_appended_command() {
        let command = "ls *.rs; rm -rf .";
        let escaped = glob::Pattern::escape(command);
        let operation = fixture_execute_operation(command);

        let actual = ["ls *", "ls *; rm -rf .?", command, &escaped, "*", "**/*"]
            .map(|pattern| fixture_execute_policy(Permission::Allow, pattern).eval(&operation));

        let expected = [
            None,
            None,
            Some(Permission::Allow),
            Some(Permission::Allow),
            Some(Permission::Allow),
            Some(Permission::Allow),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_policy_eval_deny_and_confirm_cover_appended_command() {
        let fixture = [
            fixture_execute_policy(Permission::Deny, "rm *"),
            fixture_execute_policy(Permission::Confirm, "rm *"),
            Policy::Not {
                not: Box::new(fixture_execute_policy(Permission::Allow, "rm *")),
            },
            Policy::All {
                all: vec![
                    fixture_execute_policy(Permission::Allow, "rm *"),
                    fixture_execute_policy(Permission::Deny, "*-rf*"),
                ],
            },
        ];
        let operation = fixture_execute_operation("rm -rf x; true");

        let actual = fixture.map(|policy| policy.eval(&operation));

        let expected = [
            Some(Permission::Deny),
            Some(Permission::Confirm),
            Some(Permission::Deny),
            Some(Permission::Deny),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_policy_eval_not_deny_does_not_allow_appended_command() {
        let fixture = Policy::Not {
            not: Box::new(fixture_execute_policy(Permission::Deny, "git *")),
        };

        let actual = ["git status", "git status; rm -rf ."]
            .map(|command| fixture.eval(&fixture_execute_operation(command)));

        let expected = [Some(Permission::Allow), None];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_policy_eval_simple_matching() {
        let fixture = fixture_simple_write_policy();
        let operation = fixture_write_operation();

        let actual = fixture.eval(&operation);

        assert_eq!(actual.unwrap(), Permission::Allow);
    }

    #[test]
    fn test_policy_eval_simple_not_matching() {
        let fixture = Policy::Simple {
            permission: Permission::Allow,
            rule: Rule::Write(WriteRule { write: "docs/**/*.md".to_string(), dir: None }),
        };
        let operation = fixture_write_operation();

        let actual = fixture.eval(&operation);

        assert_eq!(actual, None);
    }

    #[test]
    fn test_policy_eval_and_both_true() {
        let fixture = Policy::All {
            all: vec![
                Policy::Simple {
                    permission: Permission::Allow,
                    rule: Rule::Write(WriteRule { write: "src/**/*".to_string(), dir: None }),
                },
                Policy::Simple {
                    permission: Permission::Allow,
                    rule: Rule::Write(WriteRule { write: "**/*.rs".to_string(), dir: None }),
                },
            ],
        };
        let operation = fixture_write_operation();

        let actual = fixture.eval(&operation);

        assert_eq!(actual.unwrap(), Permission::Allow);
    }

    #[test]
    fn test_policy_eval_and_one_false() {
        let fixture = Policy::All {
            all: vec![
                Policy::Simple {
                    permission: Permission::Allow,
                    rule: Rule::Write(WriteRule { write: "src/**/*".to_string(), dir: None }),
                },
                Policy::Simple {
                    permission: Permission::Allow,
                    rule: Rule::Write(WriteRule { write: "**/*.py".to_string(), dir: None }),
                },
            ],
        };
        let operation = fixture_write_operation();

        let actual = fixture.eval(&operation);

        assert_eq!(actual, None);
    }

    #[test]
    fn test_policy_eval_and_returns_most_restrictive() {
        let fixture = |permissions: [Permission; 3]| Policy::All {
            all: permissions
                .into_iter()
                .map(|permission| Policy::Simple {
                    permission,
                    rule: Rule::Write(WriteRule { write: "src/**/*".to_string(), dir: None }),
                })
                .collect(),
        };
        let operation = fixture_write_operation();

        let actual = [
            fixture([Permission::Allow, Permission::Confirm, Permission::Deny]).eval(&operation),
            fixture([Permission::Deny, Permission::Confirm, Permission::Allow]).eval(&operation),
            fixture([Permission::Allow, Permission::Confirm, Permission::Allow]).eval(&operation),
        ];

        let expected = [
            Some(Permission::Deny),
            Some(Permission::Deny),
            Some(Permission::Confirm),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_policy_eval_and_empty() {
        let fixture = Policy::All { all: vec![] };
        let operation = fixture_write_operation();

        let actual = fixture.eval(&operation);

        assert_eq!(actual, None);
    }

    #[test]
    fn test_policy_eval_or_one_true() {
        let fixture = Policy::Any {
            any: vec![
                Policy::Simple {
                    permission: Permission::Allow,
                    rule: Rule::Write(WriteRule { write: "src/**/*.rs".to_string(), dir: None }),
                },
                Policy::Simple {
                    permission: Permission::Allow,
                    rule: Rule::Write(WriteRule { write: "**/*.py".to_string(), dir: None }),
                },
            ],
        };
        let operation = fixture_write_operation();

        let actual = fixture.eval(&operation);

        assert_eq!(actual.unwrap(), Permission::Allow);
    }

    #[test]
    fn test_policy_eval_not_inverts_result() {
        let fixture = Policy::Not {
            not: Box::new(Policy::Simple {
                permission: Permission::Allow,
                rule: Rule::Write(WriteRule { write: "**/*.py".to_string(), dir: None }),
            }),
        };
        let operation = fixture_write_operation();

        let actual = fixture.eval(&operation);

        assert_eq!(actual, None); // Rule doesn't match, so NOT of None is None
    }

    #[test]
    fn test_policy_find_rules_simple() {
        let fixture = fixture_simple_write_policy();
        let operation = fixture_write_operation();

        let actual = fixture.find_rules(&operation);

        assert_eq!(actual.len(), 1);
        assert_eq!(
            actual[0],
            &Rule::Write(WriteRule { write: "src/**/*.rs".to_string(), dir: None })
        );
    }

    #[test]
    fn test_policy_find_rules_and_multiple() {
        let rule1 = Rule::Write(WriteRule { write: "src/**/*".to_string(), dir: None });
        let rule2 = Rule::Write(WriteRule { write: "**/*.rs".to_string(), dir: None });
        let fixture = Policy::All {
            all: vec![
                Policy::Simple { permission: Permission::Allow, rule: rule1.clone() },
                Policy::Simple { permission: Permission::Allow, rule: rule2.clone() },
            ],
        };
        let operation = fixture_write_operation();

        let actual = fixture.find_rules(&operation);

        assert_eq!(actual.len(), 2);
        assert_eq!(actual[0], &rule1);
        assert_eq!(actual[1], &rule2);
    }
}
