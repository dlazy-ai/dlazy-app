use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub fn read(path: &Path) -> Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && meta.len() <= 8 * 1024 * 1024 => Ok(Some(
            fs::read_to_string(path).with_context(|| format!("无法读取 {}", path.display()))?,
        )),
        Ok(_) => bail!("配置文件不可安全编辑：{}", path.display()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub fn write(path: &Path, body: Option<&str>) -> Result<()> {
    let Some(body) = body else {
        return match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        };
    };
    let parent = path.parent().context("配置目录不存在")?;
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(body.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)
        .with_context(|| format!("无法保存 {}", path.display()))?;
    Ok(())
}

pub fn hash(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

#[derive(Serialize, Deserialize)]
pub struct SavedFile {
    path: PathBuf,
    before: Option<String>,
    applied: String,
    /// The text dLazy wrote, so its settings can be read back by meaning. Records from older
    /// versions only kept `applied`, the hash of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[cfg(unix)]
    mode: Option<u32>,
}

impl SavedFile {
    /// What the file becomes once dLazy's settings are taken out, or nothing when they are
    /// no longer all there. Settings the tool changed itself meanwhile are kept.
    fn undone(&self, tool: &str) -> Result<Option<Option<String>>> {
        let current = read(&self.path)?;
        if current == self.before || current.as_deref().map(hash).as_deref() == Some(&self.applied) {
            return Ok(Some(self.before.clone()));
        }
        let Some(text) = &self.text else {
            return Ok(None);
        };
        Ok(crate::fields::undo(tool, &self.path, self.before.as_deref(), text, current.as_deref()))
    }
}

#[derive(Serialize, Deserialize)]
pub struct Backup {
    /// The configuration the record covers, read from its file name (`restore-<tool>.json`).
    #[serde(skip)]
    tool: String,
    pub key_name: String,
    pub team_name: String,
    pub model: Option<String>,
    files: Vec<SavedFile>,
}

fn tool_of(path: &Path) -> String {
    path.file_stem()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix("restore-"))
        .unwrap_or_default()
        .to_owned()
}

impl Backup {
    pub fn load(path: &Path) -> Result<Option<Self>> {
        read(path)?
            .map(|raw| {
                let mut backup: Self = serde_json::from_str(&raw).context("本地恢复记录无法读取")?;
                backup.tool = tool_of(path);
                Ok(backup)
            })
            .transpose()
    }

    pub fn apply(
        path: &Path,
        key_name: String,
        team_name: String,
        model: Option<String>,
        changes: Vec<(PathBuf, Option<String>, String)>,
    ) -> Result<()> {
        let mut files = Vec::new();
        for (target, before, after) in &changes {
            if read(target)? != *before {
                bail!("配置已被其他程序修改：{}。请重试。", target.display());
            }
            files.push(SavedFile {
                path: target.clone(),
                before: before.clone(),
                applied: hash(after),
                text: Some(after.clone()),
                #[cfg(unix)]
                mode: fs::metadata(target).ok().map(|m| {
                    use std::os::unix::fs::PermissionsExt;
                    m.permissions().mode() & 0o777
                }),
            });
        }
        let backup = Self {
            tool: tool_of(path),
            key_name,
            team_name,
            model,
            files,
        };
        // Publish recovery information before touching any tool file.
        write(path, Some(&serde_json::to_string(&backup)?))?;
        for (target, before, after) in changes {
            let result = (|| {
                if read(&target)? != before {
                    bail!("配置已被其他程序修改：{}", target.display());
                }
                write(&target, Some(&after))
            })();
            if let Err(error) = result {
                return match backup.restore(path, false) {
                    Ok(()) => Err(error),
                    Err(restore) => Err(error.context(format!("部分配置需要恢复：{restore}"))),
                };
            }
        }
        Ok(())
    }

    /// Takes these settings out, then lets `next` write new ones. When that fails, these
    /// settings and their restore record are put back, so the tool keeps working as before.
    pub fn replace(&self, path: &Path, next: impl FnOnce() -> Result<()>) -> Result<()> {
        let applied = self
            .files
            .iter()
            .map(|file| read(&file.path))
            .collect::<Result<Vec<_>>>()?;
        let restored = self.restore_to(path, false)?;
        let Err(error) = next() else {
            return Ok(());
        };
        let undo = (|| {
            // A record left by `next` means its own clean-up failed. Leave that state alone.
            if read(path)?.is_some() {
                bail!("新配置未能完全撤回");
            }
            write(path, Some(&serde_json::to_string(self)?))?;
            for ((file, text), restored) in self.files.iter().zip(&applied).zip(&restored) {
                if read(&file.path)? != *restored {
                    bail!("配置刚被修改：{}", file.path.display());
                }
                if let Some(text) = text {
                    write(&file.path, Some(text))?;
                }
            }
            Ok(())
        })();
        Err(match undo {
            Ok(()) => error.context("更换失败，已保留原来的接入"),
            Err(undo) => error.context(format!("更换失败，原来的接入也未能还原（{undo}）")),
        })
    }

    /// The settings dLazy wrote are no longer all in effect: another program took some out
    /// or replaced them. Other edits beside them, which tools such as Codex and the ChatGPT
    /// app make on their own, do not count.
    pub fn conflict(&self) -> Result<bool> {
        for file in &self.files {
            if file.undone(&self.tool)?.is_none() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Records from older versions kept only a hash of what was written. While the file is
    /// still exactly that, keep its text too, so later edits by the tool can be told apart.
    pub fn remember(&mut self, path: &Path) -> Result<()> {
        let mut changed = false;
        for file in self.files.iter_mut().filter(|file| file.text.is_none()) {
            if let Some(current) = read(&file.path)?.filter(|text| hash(text) == file.applied) {
                file.text = Some(current);
                changed = true;
            }
        }
        if changed {
            write(path, Some(&serde_json::to_string(self)?))?;
        }
        Ok(())
    }

    pub fn restore(&self, path: &Path, force: bool) -> Result<()> {
        self.restore_to(path, force).map(drop)
    }

    /// Takes dLazy's settings out of every file and returns what each file now holds.
    /// `force` puts back the files exactly as they were before, whatever changed since.
    fn restore_to(&self, path: &Path, force: bool) -> Result<Vec<Option<String>>> {
        let mut targets = Vec::new();
        for file in &self.files {
            match force {
                true => targets.push(file.before.clone()),
                false => match file.undone(&self.tool)? {
                    Some(target) => targets.push(target),
                    None => bail!("工具配置已在应用后被修改。请保留当前配置，或确认后恢复应用前的版本。"),
                },
            }
        }
        for (file, target) in self.files.iter().zip(&targets).rev() {
            if read(&file.path)? != *target {
                write(&file.path, target.as_deref())?;
            }
            #[cfg(unix)]
            if let (Some(mode), Some(_)) = (file.mode, target) {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&file.path, fs::Permissions::from_mode(mode))?;
            }
        }
        write(path, None)?;
        Ok(targets)
    }
}

/// Changes a tool file that restore records may cover, for edits that are not part of
/// connecting a key: an MCP server, for example. The same change goes into the saved
/// "before" text of every record that covers the file, so restoring later keeps it, and a
/// file that was untouched since its key was applied still counts as untouched.
///
/// `adds` says the change puts something in. Only then is a file created that did not exist.
pub fn amend(
    records: &Path,
    target: &Path,
    adds: bool,
    transform: &dyn Fn(&str) -> Result<String>,
) -> Result<()> {
    let live = read(target)?;
    if live.is_none() && !adds {
        return Ok(());
    }
    let next = transform(live.as_deref().unwrap_or_default())
        .with_context(|| format!("无法更新 {}", target.display()))?;
    if live.as_deref() == Some(next.as_str()) {
        return Ok(());
    }
    let mut journals = Vec::new();
    for entry in fs::read_dir(records).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !(name.starts_with("restore-") && name.ends_with(".json")) {
            continue;
        }
        let path = entry.path();
        let Some(raw) = read(&path)? else { continue };
        let mut backup: Backup = serde_json::from_str(&raw).context("本地恢复记录无法读取")?;
        let mut covered = false;
        for file in backup.files.iter_mut().filter(|file| file.path == target) {
            covered = true;
            if let Some(text) = &file.text {
                let text = transform(text)?;
                file.applied = hash(&text);
                file.text = Some(text);
            } else if live.as_deref().map(hash).as_deref() == Some(&file.applied) {
                file.applied = hash(&next);
            }
            match &file.before {
                Some(text) => file.before = Some(transform(text)?),
                None if adds => file.before = Some(transform("")?),
                None => {}
            }
        }
        if covered {
            journals.push((path, raw, serde_json::to_string(&backup)?));
        }
    }
    for (path, _, text) in &journals {
        write(path, Some(text))?;
    }
    if let Err(error) = write(target, Some(&next)) {
        for (path, raw, _) in &journals {
            let _ = write(path, Some(raw));
        }
        return Err(error);
    }
    Ok(())
}

/// Copies a file or a whole folder. Links inside it stay links.
pub fn copy_all(from: &Path, to: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(from)?;
    if meta.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_all(&entry.path(), &to.join(entry.file_name()))?;
        }
        return Ok(());
    }
    #[cfg(unix)]
    if meta.file_type().is_symlink() {
        std::os::unix::fs::symlink(fs::read_link(from)?, to)?;
        return Ok(());
    }
    fs::copy(from, to)?;
    Ok(())
}

fn remove_all(path: &Path) -> std::io::Result<()> {
    if fs::symlink_metadata(path)?.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

/// Moves a file or folder, also to another disk. When that fails, it stays where it was.
pub fn relocate(from: &Path, to: &Path) -> Result<()> {
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    if let Err(error) = copy_all(from, to) {
        let _ = remove_all(to);
        return Err(error);
    }
    remove_all(from)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_outside_the_key_survives_restoring() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let journal = dir.path().join("restore-tool.json");
        let config = dir.path().join("config");
        let created = dir.path().join("created");
        write(&config, Some("original"))?;
        Backup::apply(
            &journal,
            "key".into(),
            "team".into(),
            None,
            vec![
                (
                    config.clone(),
                    Some("original".into()),
                    "original+key".into(),
                ),
                (created.clone(), None, "key".into()),
            ],
        )?;
        let add = |text: &str| Ok(format!("{text}+mcp"));
        amend(dir.path(), &config, true, &add)?;
        amend(dir.path(), &created, true, &add)?;
        assert_eq!(read(&config)?.as_deref(), Some("original+key+mcp"));
        let backup = Backup::load(&journal)?.unwrap();
        assert!(!backup.conflict()?);
        backup.restore(&journal, false)?;
        assert_eq!(read(&config)?.as_deref(), Some("original+mcp"));
        assert_eq!(read(&created)?.as_deref(), Some("+mcp"));

        // Taking something out never creates a file, and an unchanged file is left alone.
        let missing = dir.path().join("missing");
        amend(dir.path(), &missing, false, &|_| Ok("x".into()))?;
        assert!(!missing.exists());
        Ok(())
    }

    #[test]
    fn restore_keeps_new_edits_until_explicitly_confirmed() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let journal = dir.path().join("journal");
        let existing = dir.path().join("existing");
        let created = dir.path().join("created");
        write(&existing, Some("original"))?;
        Backup::apply(
            &journal,
            "key".into(),
            "team".into(),
            None,
            vec![
                (existing.clone(), Some("original".into()), "changed".into()),
                (created.clone(), None, "new".into()),
            ],
        )?;
        write(&existing, Some("external edit"))?;
        let backup = Backup::load(&journal)?.unwrap();
        assert!(backup.restore(&journal, false).is_err());
        assert_eq!(read(&existing)?.as_deref(), Some("external edit"));
        backup.restore(&journal, true)?;
        assert_eq!(read(&existing)?.as_deref(), Some("original"));
        assert!(!created.exists());
        assert!(!journal.exists());
        Ok(())
    }

    #[test]
    fn a_failed_replacement_keeps_the_earlier_settings() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let journal = dir.path().join("journal");
        let config = dir.path().join("config");
        let created = dir.path().join("created");
        write(&config, Some("original"))?;
        let first = vec![
            (config.clone(), Some("original".into()), "first key".into()),
            (created.clone(), None, "new".into()),
        ];
        Backup::apply(&journal, "first".into(), "team".into(), None, first)?;
        let record = read(&journal)?;

        let previous = Backup::load(&journal)?.unwrap();
        let error = previous
            .replace(&journal, || {
                assert_eq!(read(&config)?.as_deref(), Some("original"));
                bail!("the tool rejected the new settings")
            })
            .unwrap_err();
        assert!(format!("{error:#}").contains("已保留原来的接入"));
        assert_eq!(read(&config)?.as_deref(), Some("first key"));
        assert_eq!(read(&created)?.as_deref(), Some("new"));
        assert_eq!(read(&journal)?, record);
        assert!(!Backup::load(&journal)?.unwrap().conflict()?);

        let second = vec![(config.clone(), Some("original".into()), "second key".into())];
        previous.replace(&journal, || {
            Backup::apply(&journal, "second".into(), "team".into(), None, second)
        })?;
        assert_eq!(read(&config)?.as_deref(), Some("second key"));
        assert!(!created.exists());
        assert_eq!(Backup::load(&journal)?.unwrap().key_name, "second");
        Ok(())
    }
}
