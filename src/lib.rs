//! Nothing lives here. The binary is `src/main.rs`.
//!
//! The lib target exists so `cargo test --doc` has somewhere to hang the
//! README and the pages in `docs/`, which are compiled below.

/// The README and the guides are compiled by `cargo test --doc`, so an
/// example that stops compiling fails the build rather than the reader.
#[cfg(doctest)]
mod prose {
    #[doc = include_str!("../README.md")]
    pub struct Readme;

    #[doc = include_str!("../docs/commands.md")]
    pub struct Commands;

    #[doc = include_str!("../docs/bring-your-own-orm.md")]
    pub struct BringYourOwnOrm;

    #[doc = include_str!("../docs/foreign-databases.md")]
    pub struct ForeignDatabases;

    #[doc = include_str!("../docs/scaffolds.md")]
    pub struct Scaffolds;
}
