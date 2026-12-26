use std::fmt::{Display, Formatter};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Permission types that can be applied to operations
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    /// Allow the operation without asking
    Allow,
    /// Deny the operation without asking
    Deny,
    /// Confirm with the user before allowing
    Confirm,
}

impl Permission {
    /// Ranks the permission by how much it restricts an operation: `Allow` is
    /// the lowest, then `Confirm`, and `Deny` is the highest.
    pub fn restrictiveness(&self) -> u8 {
        match self {
            Permission::Allow => 0,
            Permission::Confirm => 1,
            Permission::Deny => 2,
        }
    }
}

impl Display for Permission {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Permission::Allow => write!(f, "ALLOW"),
            Permission::Deny => write!(f, "DENY"),
            Permission::Confirm => write!(f, "CONFIRM"),
        }
    }
}
