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
    #[cfg(unix)]
    mode: Option<u32>,
}

#[derive(Serialize, Deserialize)]
pub struct Backup {
    pub key_name: String,
    pub team_name: String,
    pub model: Option<String>,
    files: Vec<SavedFile>,
}

impl Backup {
    pub fn load(path: &Path) -> Result<Option<Self>> {
        read(path)?
            .map(|raw| serde_json::from_str(&raw).context("本地恢复记录无法读取"))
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
                #[cfg(unix)]
                mode: fs::metadata(target).ok().map(|m| {
                    use std::os::unix::fs::PermissionsExt;
                    m.permissions().mode() & 0o777
                }),
            });
        }
        let backup = Self {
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
        self.restore(path, false)?;
        let Err(error) = next() else {
            return Ok(());
        };
        let undo = (|| {
            // A record left by `next` means its own clean-up failed. Leave that state alone.
            if read(path)?.is_some() {
                bail!("新配置未能完全撤回");
            }
            write(path, Some(&serde_json::to_string(self)?))?;
            for (file, text) in self.files.iter().zip(&applied) {
                if read(&file.path)? != file.before {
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

    pub fn conflict(&self) -> Result<bool> {
        for file in &self.files {
            let current = read(&file.path)?;
            if current != file.before
                && current.as_deref().map(hash).as_deref() != Some(&file.applied)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn restore(&self, path: &Path, force: bool) -> Result<()> {
        if !force && self.conflict()? {
            bail!("工具配置已在应用后被修改。请保留当前配置，或确认后恢复应用前的版本。");
        }
        for file in self.files.iter().rev() {
            let current = read(&file.path)?;
            if current != file.before {
                if !force && current.as_deref().map(hash).as_deref() != Some(&file.applied) {
                    bail!("配置刚被修改：{}", file.path.display());
                }
                write(&file.path, file.before.as_deref())?;
            }
            #[cfg(unix)]
            if let Some(mode) = file.mode {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&file.path, fs::Permissions::from_mode(mode))?;
            }
        }
        write(path, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
