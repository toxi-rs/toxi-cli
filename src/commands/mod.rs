/// The toxi requirement every generated manifest pins. A caret on the
/// CLI's own major, so a project picks up any 4.x without a new CLI.
pub const TOXI_VERSION: &str = "4";

pub mod build;
pub mod db_runner;
pub mod deploy;
pub mod dev;
pub mod doctor;
pub mod make;
pub mod migrate;
pub mod new;
pub mod queue;
pub mod run;
pub mod seed;
pub mod sql_script;
pub mod tinker;
pub mod vercel;
pub mod profile;
pub mod process_manager;
pub mod output;

pub use new::create_project_with_orm;
