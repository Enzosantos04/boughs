//! What a session changed, read from the output of `git diff`.

/// Above these limits, the interface would take too long to draw the file.
const MAX_LINES: usize = 5_000;
const MAX_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diff {
    pub files: Vec<ChangedFile>,
    /// Whether the session has changes that are not in a commit yet.
    pub uncommitted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: String,
    /// If the file was renamed.
    pub old_path: Option<String>,
    /// `None` in binary files.
    pub lines: Option<LineCount>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineCount {
    pub added: u32,
    pub removed: u32,
}

/// Has no hunks if the file is binary or empty, or if only its name or mode changed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileDiff {
    pub hunks: Vec<Hunk>,
    /// Whether the end was left out for being too long.
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// The function or section that git found the hunk in. May be empty.
    pub heading: String,
    pub lines: Vec<DiffLine>,
}

/// A line without an old number was added, and one without a new number was removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub text: String,
}

impl ChangedFile {
    /// Reads `git diff --numstat -z`: `added removed path`, separated by tabs.
    /// A renamed file has an empty path, and the old and the new one come next.
    pub fn parse_list(numstat: &str) -> Option<Vec<Self>> {
        let mut fields = numstat.split_terminator('\0');
        let mut files = Vec::new();
        while let Some(entry) = fields.next() {
            let mut columns = entry.splitn(3, '\t');
            let (added, removed, path) = (columns.next()?, columns.next()?, columns.next()?);
            let lines = if added == "-" {
                None
            } else {
                Some(LineCount {
                    added: added.parse().ok()?,
                    removed: removed.parse().ok()?,
                })
            };
            let (old_path, path) = if path.is_empty() {
                (Some(fields.next()?.to_string()), fields.next()?)
            } else {
                (None, path)
            };
            files.push(Self {
                path: path.to_string(),
                old_path,
                lines,
            });
        }
        Some(files)
    }
}

impl FileDiff {
    /// Reads the patch of a single file.
    pub fn parse(patch: &str) -> Option<Self> {
        let mut diff = Self::default();
        let (mut old, mut new) = (0, 0);
        let (mut count, mut bytes) = (0, 0);
        for line in patch.split_terminator('\n') {
            // Inside a hunk, every line starts with a space, `+`, `-` or `\`.
            if let Some(header) = line.strip_prefix("@@ ") {
                let (ranges, heading) = header.split_once(" @@")?;
                let (old_range, new_range) = ranges.split_once(' ')?;
                old = first_line(old_range.strip_prefix('-')?)?;
                new = first_line(new_range.strip_prefix('+')?)?;
                diff.hunks.push(Hunk {
                    heading: heading.trim().to_string(),
                    lines: Vec::new(),
                });
                continue;
            }
            let Some(hunk) = diff.hunks.last_mut() else {
                // The file header, before the first hunk.
                continue;
            };
            let (is_old, is_new) = match line.as_bytes().first() {
                Some(b'+') => (false, true),
                Some(b'-') => (true, false),
                // Git can be set to leave out the space of an empty line.
                Some(b' ') | None => (true, true),
                // "\ No newline at end of file"
                _ => continue,
            };
            count += 1;
            bytes += line.len();
            if count > MAX_LINES || bytes > MAX_BYTES {
                diff.truncated = true;
                break;
            }
            hunk.lines.push(DiffLine {
                old: is_old.then_some(old),
                new: is_new.then_some(new),
                text: line.get(1..).unwrap_or_default().to_string(),
            });
            old += u32::from(is_old);
            new += u32::from(is_new);
        }
        Some(diff)
    }
}

/// `41,8` or, for a single line, `41`.
fn first_line(range: &str) -> Option<u32> {
    range.split(',').next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(old: Option<u32>, new: Option<u32>, text: &str) -> DiffLine {
        DiffLine {
            old,
            new,
            text: text.to_string(),
        }
    }

    #[test]
    fn reads_the_changed_files() {
        let files = ChangedFile::parse_list(
            "7\t3\tsrc/a b.ts\0-\t-\tlogo.png\x000\t1\t\0old\tname.ts\0new.ts\0",
        );
        let file = |path: &str, old_path: Option<&str>, lines: Option<(u32, u32)>| ChangedFile {
            path: path.to_string(),
            old_path: old_path.map(str::to_string),
            lines: lines.map(|(added, removed)| LineCount { added, removed }),
        };
        assert_eq!(
            files.unwrap(),
            [
                file("src/a b.ts", None, Some((7, 3))),
                file("logo.png", None, None),
                file("new.ts", Some("old\tname.ts"), Some((0, 1))),
            ]
        );
        assert_eq!(ChangedFile::parse_list("").unwrap(), []);
        assert_eq!(ChangedFile::parse_list("nonsense"), None);
    }

    #[test]
    fn numbers_the_lines_of_a_patch() {
        let patch = "diff --git a/f b/f\n--- a/f\n+++ b/f\n\
                     @@ -41,3 +41,4 @@ function checkout() {\n a\n--- b\n+++ c\n+d\n\n\
                     @@ -90 +91 @@\n-x\n\\ No newline at end of file\n+x\n";
        assert_eq!(
            FileDiff::parse(patch).unwrap(),
            FileDiff {
                hunks: vec![
                    Hunk {
                        heading: "function checkout() {".to_string(),
                        lines: vec![
                            line(Some(41), Some(41), "a"),
                            line(Some(42), None, "-- b"),
                            line(None, Some(42), "++ c"),
                            line(None, Some(43), "d"),
                            line(Some(43), Some(44), ""),
                        ],
                    },
                    Hunk {
                        heading: String::new(),
                        lines: vec![line(Some(90), None, "x"), line(None, Some(91), "x")],
                    },
                ],
                truncated: false,
            }
        );
    }

    #[test]
    fn has_no_hunks_without_text_changes() {
        for patch in [
            "",
            "diff --git a/f b/f\nBinary files a/f and b/f differ\n",
            "diff --git a/a b/b\nsimilarity index 100%\nrename from a\nrename to b\n",
        ] {
            assert_eq!(FileDiff::parse(patch), Some(FileDiff::default()));
        }
    }

    #[test]
    fn leaves_out_the_end_of_a_long_patch() {
        let patch = format!("@@ -0,0 +1,9000 @@\n{}", "+line\n".repeat(9_000));
        let diff = FileDiff::parse(&patch).unwrap();
        assert!(diff.truncated);
        assert_eq!(diff.hunks[0].lines.len(), MAX_LINES);
    }
}
