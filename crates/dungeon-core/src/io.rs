//! Load and save projects.
//!
//! The native format is NOVA text (`.nova`). Projects of the upstream browser editor
//! (`.json`) can be imported, but not written back.

mod upstream;

pub use upstream::{ImportError, import_upstream_json};

use crate::model::{FORMAT_VERSION, Project};

/// An error while reading or writing a NOVA project.
#[derive(Debug, thiserror::Error)]
pub enum NovaError {
    /// The text is not a valid NOVA project.
    #[error("not a valid project file: {0}")]
    Parse(String),
    /// The project cannot be written as NOVA.
    #[error("cannot write the project: {0}")]
    Write(String),
    /// The project has a format version that this program does not know.
    #[error("project format version {found} is newer than {FORMAT_VERSION}")]
    Version {
        /// The version in the file.
        found: u32,
    },
}

/// Write `project` as NOVA text.
///
/// # Errors
///
/// Returns [`NovaError::Write`] when the serializer rejects a value.
pub fn to_nova(project: &Project) -> Result<String, NovaError> {
    novafile::serde::to_string(project).map_err(|e| NovaError::Write(e.to_string()))
}

/// Read a project from NOVA text.
///
/// # Errors
///
/// Returns [`NovaError::Parse`] for text that is not a project, and [`NovaError::Version`]
/// for a project from a newer format.
pub fn from_nova(text: &str) -> Result<Project, NovaError> {
    let project: Project =
        novafile::serde::from_str(text).map_err(|e| NovaError::Parse(e.to_string()))?;
    if project.version > FORMAT_VERSION {
        return Err(NovaError::Version {
            found: project.version,
        });
    }

    Ok(project)
}

/// Read a project from a file. Files that end in `.json` are imported as upstream projects.
///
/// # Errors
///
/// Returns an error when the file cannot be read or does not hold a project.
pub fn load_path(path: &std::path::Path) -> Result<Project, LoadError> {
    let text = std::fs::read_to_string(path)?;
    let is_json = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"));

    if is_json {
        Ok(import_upstream_json(&text)?)
    } else {
        Ok(from_nova(&text)?)
    }
}

/// Write a project to a NOVA file.
///
/// The file is written to a temporary file next to it first and then renamed, so a failed
/// write does not destroy the old file.
///
/// # Errors
///
/// Returns an error when the project cannot be written or the file system fails.
pub fn save_path(project: &Project, path: &std::path::Path) -> Result<(), LoadError> {
    let text = to_nova(project)?;
    let tmp = path.with_extension("nova.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// An error while reading or writing a project file.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The file system failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// The NOVA text is not valid.
    #[error(transparent)]
    Nova(#[from] NovaError),
    /// The upstream JSON is not valid.
    #[error(transparent)]
    Import(#[from] ImportError),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The upstream sample game, a test fixture.
    const SAMPLE: &str = include_str!("../../../tests/fixtures/default.json");

    /// The sample imports, and survives a NOVA write and read without change.
    #[test]
    fn sample_round_trips_through_nova() {
        let project = import_upstream_json(SAMPLE).expect("the sample imports");
        let text = to_nova(&project).expect("the sample writes");
        let back = from_nova(&text).expect("the written text reads");

        assert_eq!(project, back);
    }

    /// A sound with designer settings survives the round trip, next to sounds without.
    #[test]
    fn designed_sound_round_trips() {
        let mut project = import_upstream_json(SAMPLE).expect("the sample imports");
        let layer = crate::model::Layer::new("C64 Bass".into());
        project.sounds[1].synth = Some(crate::model::SoundSynth {
            layers: vec![layer.clone(), layer],
        });
        let text = to_nova(&project).expect("the project writes");
        let back = from_nova(&text).expect("the written text reads");

        assert_eq!(project, back);
    }

    /// A newer format version is refused.
    #[test]
    fn newer_version_is_refused() {
        let mut project = import_upstream_json(SAMPLE).expect("the sample imports");
        project.version = FORMAT_VERSION + 1;
        let text = to_nova(&project).expect("the sample writes");

        assert!(matches!(from_nova(&text), Err(NovaError::Version { .. })));
    }
}
