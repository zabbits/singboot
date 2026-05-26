use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathValidation {
    Valid,
    Missing,
    WrongExtension,
    NotDirectory,
}

impl PathValidation {
    pub fn is_valid(&self) -> bool {
        matches!(self, Self::Valid)
    }

    pub fn message(&self) -> &'static str {
        match self {
            Self::Valid => "valid",
            Self::Missing => "file not found",
            Self::WrongExtension => "select a .json file",
            Self::NotDirectory => "select a folder",
        }
    }
}

pub fn validate_sing_box_path(path: impl AsRef<Path>) -> PathValidation {
    let path = normalize_path_input(path);
    if !path.is_file() {
        return PathValidation::Missing;
    }

    PathValidation::Valid
}

pub fn validate_config_path(path: impl AsRef<Path>) -> PathValidation {
    let path = normalize_path_input(path);
    if !path.is_file() {
        return PathValidation::Missing;
    }

    let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
        return PathValidation::WrongExtension;
    };

    if ext.eq_ignore_ascii_case("json") {
        PathValidation::Valid
    } else {
        PathValidation::WrongExtension
    }
}

pub fn validate_data_dir(path: impl AsRef<Path>) -> PathValidation {
    let path = normalize_path_input(path);
    if path.is_dir() {
        PathValidation::Valid
    } else if path.exists() {
        PathValidation::NotDirectory
    } else {
        PathValidation::Missing
    }
}

pub fn normalize_path_input(path: impl AsRef<Path>) -> PathBuf {
    let raw = path.as_ref().as_os_str().to_string_lossy();
    let trimmed = raw.trim();
    let unquoted = strip_matching_quotes(trimmed);
    PathBuf::from(unquoted)
}

fn strip_matching_quotes(value: &str) -> &str {
    if value.len() < 2 {
        return value;
    }

    let Some(first) = value.chars().next() else {
        return value;
    };
    let Some(last) = value.chars().next_back() else {
        return value;
    };

    if matches!(first, '"' | '\'') && first == last {
        &value[first.len_utf8()..value.len() - last.len_utf8()]
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, fs};

    #[test]
    fn validates_expected_paths() {
        let dir = env::temp_dir().join(format!("singboot-validation-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("sing-box.exe");
        let config = dir.join("config.json");
        let alt_core = dir.join("sing-box");
        let data_dir = dir.join("data");
        let wrong_config = dir.join("sing-box.txt");
        fs::write(&exe, b"").unwrap();
        fs::write(&config, b"{}").unwrap();
        fs::write(&alt_core, b"").unwrap();
        fs::create_dir_all(&data_dir).unwrap();
        fs::write(&wrong_config, b"").unwrap();

        assert_eq!(validate_sing_box_path(&exe), PathValidation::Valid);
        assert_eq!(validate_sing_box_path(&alt_core), PathValidation::Valid);
        assert_eq!(validate_config_path(&config), PathValidation::Valid);
        assert_eq!(validate_data_dir(&data_dir), PathValidation::Valid);
        assert_eq!(validate_data_dir(&config), PathValidation::NotDirectory);
        assert_eq!(
            validate_config_path(&wrong_config),
            PathValidation::WrongExtension
        );

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn normalizes_quoted_and_padded_path_inputs() {
        let dir = env::temp_dir().join(format!(
            "singboot-validation-normalized-{}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("sing-box.exe");
        let config = dir.join("config.json");
        let data_dir = dir.join("data");
        fs::write(&exe, b"").unwrap();
        fs::write(&config, b"{}").unwrap();
        fs::create_dir_all(&data_dir).unwrap();

        assert_eq!(
            validate_sing_box_path(format!("  \"{}\"  ", exe.display())),
            PathValidation::Valid
        );
        assert_eq!(
            validate_config_path(format!("  '{}'  ", config.display())),
            PathValidation::Valid
        );
        assert_eq!(
            validate_data_dir(format!("  \"{}\"  ", data_dir.display())),
            PathValidation::Valid
        );

        let _ = fs::remove_dir_all(dir);
    }
}
