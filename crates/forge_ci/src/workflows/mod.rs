//! Workflow definitions for CI/CD

mod all_targets;
mod audit;
mod autofix;
mod ci;
mod labels;
mod licenses;
mod npm;
mod plans;
mod release_drafter;
mod release_publish;
mod sign_off;
mod stale;
mod title;

pub use all_targets::*;
pub use audit::*;
pub use autofix::*;
pub use ci::*;
pub use labels::*;
pub use licenses::*;
pub use npm::*;
pub use plans::*;
pub use release_drafter::*;
pub use release_publish::*;
pub use sign_off::*;
pub use stale::*;
pub use title::*;
