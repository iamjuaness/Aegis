//! Cleanup providers (Stage 5) that do not fit a folder rule of the catalog:
//!
//! - `tool`: runs the own command of a tool (npm, pip, docker...) to clean its data.
//! - `trash`: size of the Recycle Bin or the trash, and empty it with the OS mechanism.
//! - `docker`: build cache of Docker, cleaned by the Docker CLI only.
//! - `apps`: the programs on this computer. Read only.
//! - `duplicates`: files with the same contents. Read only.
//! - `system`: a fixed list of Windows system folders (deep clean). It needs administrator
//!   rights, and the app restarts elevated on request.
//! - `task`: the task of Windows for the scheduled runs.
//!
//! Folder caches (browsers, development tools, applications) and residual data are rules
//! of the catalog in `rules/`; `aegis-application` cleans them.
pub mod apps;
pub mod docker;
pub mod duplicates;
pub mod system;
pub mod task;
pub mod tool;
pub mod trash;

#[cfg(test)]
mod tests;
