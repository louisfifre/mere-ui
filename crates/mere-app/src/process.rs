
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

pub trait Launcher {
    fn spawn(&self, cmd: &mut Command) -> io::Result<Child>;
    fn stop(&self, child: &mut Child) -> io::Result<()>;
    fn open_folder(&self, path: &Path) -> io::Result<()>;
    fn choose_folder(&self, title: &str) -> io::Result<Option<PathBuf>> {
        let _ = title;
        Ok(None)
    }
}
