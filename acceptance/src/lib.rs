//! Black-box tests of the small core: they know the command line, the files and the scripted agent, never the code.
//!
//! [`script`] is the language a test uses to tell the scripted agent what to do, and the record the agent leaves.
//! [`world`] is one throwaway installation: a bare repository, a home, and the real `small` and `small-engine`.

pub mod script;
pub mod world;

pub use script::{Call, Turn};
pub use world::{Out, Running, World};
