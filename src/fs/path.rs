use crate::FsError;

pub struct PathParser;

impl PathParser {
    /// Extracts the parent path and target filename/directory name.
    /// Example: "/a/b/file.txt" -> (["a", "b"], "file.txt")
    pub fn parse(path: &str) -> Result<(Vec<&str>, &str), FsError> {
        let clean = path.trim_matches('/');
        if clean.is_empty() {
            return Err(FsError::OutOfBounds);
        }

        let mut parts: Vec<&str> = clean.split('/').filter(|s| !s.is_empty()).collect();
        let name = parts.pop().ok_or(FsError::NotFound)?;

        Ok((parts, name))
    }
}
