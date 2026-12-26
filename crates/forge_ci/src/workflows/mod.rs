//! Workflow definitions for CI/CD

mod audit;
mod autofix;
mod ci;
mod labels;
mod licenses;
mod npm;
mod release_drafter;
mod release_publish;
mod stale;

pub use audit::*;
pub use autofix::*;
pub use ci::*;
pub use labels::*;
pub use licenses::*;
pub use npm::*;
pub use release_drafter::*;
pub use release_publish::*;
pub use stale::*;
