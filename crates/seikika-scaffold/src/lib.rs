//! Run a Backstage software template without Backstage.
//!
//! This is about the box: carrying a template that a team already has. The template file and its
//! skeleton stay as they are, and still work in Backstage. The expression engine is the one that
//! Backstage uses ([`js`]); the steps that work on files are implemented here over files in memory
//! ([`run`]); and the steps that change something outside are handed to the caller, which has the
//! credentials ([`run::Need::Operation`]).

pub mod js;
pub mod location;
pub mod publish;
pub mod run;
pub mod workspace;

pub use run::{Change, Need, Operation, Options, Run, State};
pub use workspace::{File, Tree};
