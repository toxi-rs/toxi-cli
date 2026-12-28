//! The `toxi` command line tool. Install it with `cargo install toxi-cli`
//! and run `toxi --help`. This library target has no public API.

// The README and docs pages are compiled as doctests.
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
