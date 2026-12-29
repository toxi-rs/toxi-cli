//! Checks made before a declared command starts.

use super::{Fallible, Runner, Spec, Verb};

impl Runner {
    /// A missing binary is a sentence with the fix in it, not "No such file".
    pub(super) fn preflight(&self, spec: &Spec) -> Fallible<()> {
        let program = match self.tool {
            Some(t) if self.is_preset(spec) => {
                t.precheck(&self.migrations.dir)?;
                Some(t.program().to_string())
            }
            _ => match spec {
                Spec::Argv(_) => spec.program(),
                Spec::Line(_) => None, // the shell will say
            },
        };
        let Some(program) = program else { return Ok(()) };
        if super::tools::on_path(&program) {
            return Ok(());
        }
        let mut msg = format!("`{program}` was not found on PATH, and `{}` needs it.", self.display(spec));
        if let Some(t) = self.tool.filter(|_| self.is_preset(spec)) {
            let how = if self.detected { "found in Cargo.toml" } else { "set in toxi.toml" };
            msg.push_str(&format!(
                "\nThis project's migrations run with {} ({how}). Install it with:\n  {}",
                t.name(),
                t.install_hint().replace('\n', "\n  ")
            ));
        }
        Err(msg.into())
    }

    fn is_preset(&self, spec: &Spec) -> bool {
        let Some(t) = self.tool else { return false };
        [Verb::Run, Verb::Revert, Verb::Status, Verb::New]
            .iter()
            .any(|v| t.preset(*v).as_ref() == Some(spec))
    }
}
