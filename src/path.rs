use std::fs;
use std::io;
use std::io::Write;
use std::path::{Path, PathBuf};

pub trait StringFromPath {
    /// Gets a str representation of the path.
    ///
    /// If path is not a valid Unicode, then it returns empty str.
    fn as_str(&self) -> &str;

    /// Gets a str representation of the filename part from path.
    ///
    /// If path is not a valid Unicode or does not have a last part (filename or directory name),
    /// then returns empty str.
    fn name_as_str(&self) -> &str;

    /// Gets a str representation of the filename without file extension part from path.
    ///
    /// An extension is the part after the last `'.'`.
    ///
    /// If path is not a valid Unicode or does not have a last part (filename or directory name),
    /// then returns empty str.
    fn stem_as_str(&self) -> &str;

    /// Gets a str representation of the file extension without filename part from path.
    ///
    /// An extension is the part after the last `'.'`.
    ///
    /// If path is not a valid Unicode or does not have a last part (filename or directory name),
    /// or any extension, then returns empty str.
    fn ext_as_str(&self) -> &str;

    /// Gets a lossy string representation of the path.
    ///
    /// Any non valid Unicode character is converted into a question mark block, such as
    /// to `"ab�.de"`.
    fn as_string(&self) -> String;

    /// Gets a lossy string representation of the filename part from path.
    ///
    /// Any non valid Unicode character is replaced by the replacement character that looks like:
    /// `� `
    ///
    /// If path does not contain a filename part, then returns empty string.
    fn name_as_string(&self) -> String;

    /// Gets a lossy string representation of the filename without file extenstion part from path.
    ///
    /// An extension is the part after the last `'.'`.
    ///
    /// Any non valid Unicode character is replaced by the replacement character that looks like:
    /// `� `
    ///
    /// If path does not contain a filename part, then returns empty string.
    fn stem_as_string(&self) -> String;

    /// Gets a lossy string representation of the file extenstion without filename part from path.
    ///
    /// An extension is the part after the last `'.'`.
    ///
    /// Any non valid Unicode character is replaced by the replacement character that looks like:
    /// `� `
    ///
    /// If path does not contain a filename part or any extension, then returns empty string.
    fn ext_as_string(&self) -> String;
}

impl<T: AsRef<Path>> StringFromPath for T {
    fn as_str(&self) -> &str {
        self.as_ref().as_os_str().to_str().unwrap_or_default()
    }

    fn name_as_str(&self) -> &str {
        self.as_ref()
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
    }

    fn stem_as_str(&self) -> &str {
        self.as_ref()
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
    }

    fn ext_as_str(&self) -> &str {
        self.as_ref()
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
    }

    fn as_string(&self) -> String {
        self.as_ref().to_string_lossy().to_string()
    }

    fn name_as_string(&self) -> String {
        self.as_ref()
            .file_name()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default()
            .to_string()
    }

    fn stem_as_string(&self) -> String {
        self.as_ref()
            .file_stem()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default()
            .to_string()
    }

    fn ext_as_string(&self) -> String {
        self.as_ref()
            .extension()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default()
            .to_string()
    }
}

pub trait ResolvePath {
    /// Replaces leading tilde `'~'` with path to users home directory.
    ///
    /// Home directory on Unix/Linux in example would be something like "/home/user".
    ///
    /// If there is no leading tilde character, then path is not changed, besides converted into
    /// a `PathBuf`.
    fn expand_tilde(&self) -> PathBuf;

    /// Expands tilde and gets absolute path with all components and symbolic links resolved.
    ///
    /// This operation checks the file on this disk and resolves all path components of it. Leading
    /// tilde `'~'` characters is replaced with path to users home directory.
    ///
    /// # Errors
    ///
    /// Returns an error (but not limited to these error cases) if the file does not exist or any
    /// non final componnent is not a directory.
    fn fullpath(&self) -> io::Result<PathBuf>;

    /// Gets the relative path compared to a base path.
    ///
    /// A new relative `PathBuf` is calculated if the path is part of `dir`. Otherwise `None` is
    /// returned
    fn relative_to(&self, dir: &Path) -> Option<PathBuf>;
}

impl<T: AsRef<Path>> ResolvePath for T {
    fn expand_tilde(&self) -> PathBuf {
        PathBuf::from(shellexpand::tilde(self.as_str()).to_string())
    }

    fn fullpath(&self) -> io::Result<PathBuf> {
        self.expand_tilde().canonicalize()
    }

    fn relative_to(&self, dir: &Path) -> Option<PathBuf> {
        self.as_ref().strip_prefix(dir).ok().map(Path::to_path_buf)
    }
}

pub trait ManageFile {
    /// Create all directory parts on disk before the last component.
    ///
    /// Final component is ignored, whether it is a file or directory themselves, and its parent
    /// part is created as a directory on the disk.
    ///
    /// # Errors
    ///
    /// Returns an error if no parent is available, or could not be created otherwise.
    fn create_parent(&self) -> io::Result<PathBuf>;

    /// Writes all `data` content of a str as bytes into a file on disk.
    ///
    /// An existing file is being overwritten. An empty str will not call internal `write()`
    /// function at all.
    ///
    /// # Errors
    ///
    /// Returns first non `ErrorKind::Interrupted` from underlying `write()` function.
    fn write_file(&self, data: &str) -> anyhow::Result<()>;

    /// Appends the contents of all `data` content of a str as string in a file on disk.
    ///
    /// New `data` is only added after an existing file's content.
    ///
    /// # Errors
    ///
    /// Returns an error if existing file does not exist, cannot be accessed or opened,
    /// or on other typical filesystem errors like full disk and so on.
    fn append_file(&self, data: &str) -> anyhow::Result<()>;
}

impl<T: AsRef<Path>> ManageFile for T {
    fn create_parent(&self) -> io::Result<PathBuf> {
        match self.as_ref().parent() {
            Some(parent) => {
                if !parent.is_dir() {
                    fs::create_dir_all(parent)?;
                }
                Ok(parent.to_path_buf())
            }
            None => Err(io::Error::other("No parent available for path.")),
        }
    }

    fn write_file(&self, data: &str) -> anyhow::Result<()> {
        let mut file = fs::File::create(self)?;
        file.write_all(data.as_bytes())?;

        Ok(())
    }

    fn append_file(&self, data: &str) -> anyhow::Result<()> {
        let mut file = fs::OpenOptions::new().append(true).open(self)?;
        write!(file, "{data}")?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    #[test]
    fn test_valid_unicode_paths() {
        let path = Path::new("/home/user/document.txt");

        assert_eq!(path.as_str(), "/home/user/document.txt");
        assert_eq!(path.name_as_str(), "document.txt");
        assert_eq!(path.stem_as_str(), "document");
        assert_eq!(path.ext_as_str(), "txt");
        assert_eq!(path.as_string(), "/home/user/document.txt");
        assert_eq!(path.name_as_string(), "document.txt");
        assert_eq!(path.stem_as_string(), "document");
        assert_eq!(path.ext_as_string(), "txt");
    }

    #[test]
    // Ignored on my Linux system until I understand why this fails and how to make it work.
    // Most likely Rust's Path library works differently depending on what OS I run it??
    #[ignore]
    fn test_windows_paths() {
        let path = Path::new("C:\\Users\\John\\file.txt");

        assert_eq!(path.as_str(), "C:\\Users\\John\\file.txt");
        assert_eq!(path.name_as_str(), "file.txt");
        assert_eq!(path.stem_as_str(), "file");
        assert_eq!(path.ext_as_str(), "txt");
    }

    #[test]
    fn test_no_extension() {
        let path = Path::new("/home/user/document");

        assert_eq!(path.as_str(), "/home/user/document");
        assert_eq!(path.name_as_str(), "document");
        assert_eq!(path.stem_as_str(), "document");
        assert_eq!(path.ext_as_str(), "");
        assert_eq!(path.as_string(), "/home/user/document");
        assert_eq!(path.name_as_string(), "document");
        assert_eq!(path.stem_as_string(), "document");
        assert_eq!(path.ext_as_string(), "");
    }

    #[test]
    fn test_multiple_dots() {
        let path = Path::new("/home/user/my.file.name.txt");

        assert_eq!(path.as_str(), "/home/user/my.file.name.txt");
        assert_eq!(path.name_as_str(), "my.file.name.txt");
        assert_eq!(path.stem_as_str(), "my.file.name");
        assert_eq!(path.ext_as_str(), "txt");
    }

    #[test]
    fn test_dotfile_with_extension() {
        let path = Path::new(".hidden.txt");

        assert_eq!(path.as_str(), ".hidden.txt");
        assert_eq!(path.name_as_str(), ".hidden.txt");
        assert_eq!(path.stem_as_str(), ".hidden");
        assert_eq!(path.ext_as_str(), "txt");
    }

    #[test]
    fn test_dotfile() {
        let path = Path::new(".hidden");

        assert_eq!(path.as_str(), ".hidden");
        assert_eq!(path.name_as_str(), ".hidden");
        assert_eq!(path.stem_as_str(), ".hidden");
        assert_eq!(path.ext_as_str(), "");
    }

    #[test]
    fn test_root_directory() {
        let path = Path::new("/");

        assert_eq!(path.as_str(), "/");
        assert_eq!(path.name_as_str(), "");
        assert_eq!(path.stem_as_str(), "");
        assert_eq!(path.ext_as_str(), "");
    }

    #[test]
    fn test_current_directory() {
        let path = Path::new(".");

        assert_eq!(path.as_str(), ".");
        assert_eq!(path.name_as_str(), "");
        assert_eq!(path.stem_as_str(), "");
        assert_eq!(path.ext_as_str(), "");
    }

    #[test]
    fn test_parent_directory() {
        let path = Path::new("..");

        assert_eq!(path.as_str(), "..");
        assert_eq!(path.name_as_str(), "");
        assert_eq!(path.stem_as_str(), "");
        assert_eq!(path.ext_as_str(), "");
    }

    #[test]
    fn test_empty_path() {
        let path = Path::new("");

        assert_eq!(path.as_str(), "");
        assert_eq!(path.name_as_str(), "");
        assert_eq!(path.stem_as_str(), "");
        assert_eq!(path.ext_as_str(), "");
    }

    #[test]
    fn test_unicode_paths() {
        let path = Path::new("/home/user/cafés.txt");

        assert_eq!(path.as_str(), "/home/user/cafés.txt");
        assert_eq!(path.name_as_str(), "cafés.txt");
        assert_eq!(path.stem_as_str(), "cafés");
        assert_eq!(path.ext_as_str(), "txt");
        assert_eq!(path.as_string(), "/home/user/cafés.txt");
    }

    #[test]
    // TODO: Needs a Windows variant of from_bytes.
    #[cfg(target_os = "linux")]
    fn test_non_unicode_paths() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        // Create a path with invalid UTF-8 bytes
        let bytes = b"/home/user/\xFF\xFE.txt";
        let os_str = OsStr::from_bytes(bytes);
        let path = Path::new(os_str);

        // These should return empty strings since they're not valid Unicode
        assert_eq!(path.as_str(), "");
        assert_eq!(path.name_as_str(), "");
        assert_eq!(path.stem_as_str(), "");
        // Besides file extension, because it is valid Unicode
        assert_eq!(path.ext_as_str(), "txt");

        // But lossy conversion should work
        assert!(!path.as_string().is_empty());
        assert!(!path.name_as_string().is_empty());
        assert!(!path.stem_as_string().is_empty());
        assert!(!path.ext_as_string().is_empty());
    }

    #[test]
    fn test_nested_directories() {
        let path = Path::new("/a/b/c/d/file.ext");

        assert_eq!(path.as_str(), "/a/b/c/d/file.ext");
        assert_eq!(path.name_as_str(), "file.ext");
        assert_eq!(path.stem_as_str(), "file");
        assert_eq!(path.ext_as_str(), "ext");
    }

    #[test]
    fn test_relative_paths() {
        let path = Path::new("subdir/file.txt");

        assert_eq!(path.as_str(), "subdir/file.txt");
        assert_eq!(path.name_as_str(), "file.txt");
        assert_eq!(path.stem_as_str(), "file");
        assert_eq!(path.ext_as_str(), "txt");
    }

    #[test]
    fn test_path_buf() {
        let path = PathBuf::from("/home/user/document.txt");

        assert_eq!(path.as_str(), "/home/user/document.txt");
        assert_eq!(path.name_as_str(), "document.txt");
        assert_eq!(path.stem_as_str(), "document");
        assert_eq!(path.ext_as_str(), "txt");
    }

    #[test]
    fn test_lossy_consistency() {
        let path = Path::new("/home/user/test.txt");

        let str_result = path.as_string();
        let name_result = path.name_as_string();
        let stem_result = path.stem_as_string();
        let ext_result = path.ext_as_string();

        // Verify they're all valid strings
        assert!(!str_result.is_empty());
        assert!(!name_result.is_empty());
        assert!(!stem_result.is_empty());
        assert!(!ext_result.is_empty());

        // Verify the relationships still hold in lossy form
        assert!(str_result.contains("test.txt"));
        assert!(name_result.contains("test.txt"));
        assert!(stem_result.contains("test"));
        assert!(ext_result.contains("txt"));
    }

    #[test]
    fn test_directory_only_paths() {
        let path = Path::new("/home/user/");

        assert_eq!(path.as_str(), "/home/user/");
        assert_eq!(path.name_as_str(), "user");
        assert_eq!(path.stem_as_str(), "user");
        assert_eq!(path.ext_as_str(), "");
    }

    #[test]
    fn test_path_ending_with_dot() {
        let path = Path::new("/home/user/file.");

        assert_eq!(path.as_str(), "/home/user/file.");
        assert_eq!(path.name_as_str(), "file.");
        assert_eq!(path.stem_as_str(), "file");
        assert_eq!(path.ext_as_str(), "");
    }

    #[test]
    fn test_path_filename_starting_with_dot() {
        let path = Path::new("/home/user/.hidden");

        assert_eq!(path.as_str(), "/home/user/.hidden");
        assert_eq!(path.name_as_str(), ".hidden");
        assert_eq!(path.stem_as_str(), ".hidden");
        assert_eq!(path.ext_as_str(), "");
    }
}
