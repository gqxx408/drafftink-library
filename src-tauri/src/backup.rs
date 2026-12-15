//! 启动自动备份 + 迁移前强制备份 + 手动备份/恢复（设计文档 §6.3 / §10.3）
//! 保留最近 7 份，文件名含 RFC3339 UTC 时间戳（冒号替换为连字符以兼容 Windows）

use crate::error::{AppError, AppResult};
use std::fs;
use std::path::{Path, PathBuf};

pub const BACKUP_KEEP: usize = 7;

pub struct BackupConfig {
    pub db_path: PathBuf,
    pub backup_dir: PathBuf,
}

fn stamp() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H-%M-%S%.3fZ")
        .to_string()
}

/// 备份数据库文件（WAL 模式下主库文件即完整快照，配合 checkpoint）
pub fn backup(cfg: &BackupConfig) -> AppResult<PathBuf> {
    if !cfg.db_path.exists() {
        return Err(AppError::Io("数据库文件不存在，无法备份".into()));
    }
    fs::create_dir_all(&cfg.backup_dir)
        .map_err(|e| AppError::Io(format!("创建备份目录失败: {e}")))?;

    let name = format!("library-{}.sqlite3", stamp());
    let dest = cfg.backup_dir.join(name);
    fs::copy(&cfg.db_path, &dest)
        .map_err(|e| AppError::Io(format!("复制数据库失败: {e}")))?;

    prune(&cfg.backup_dir)?;
    Ok(dest)
}

/// 保留最近 N 份，删除更旧的
fn prune(dir: &Path) -> AppResult<()> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| AppError::Io(format!("读取备份目录失败: {e}")))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("sqlite3"))
        .collect();
    files.sort();
    if files.len() > BACKUP_KEEP {
        for old in &files[..files.len() - BACKUP_KEEP] {
            let _ = fs::remove_file(old);
        }
    }
    Ok(())
}

/// 从指定备份恢复：先备份当前库，再用备份覆盖
pub fn restore(cfg: &BackupConfig, from: &Path) -> AppResult<()> {
    if !from.exists() {
        return Err(AppError::Io("备份文件不存在".into()));
    }
    backup(cfg)?; // 恢复前先保命
    fs::copy(from, &cfg.db_path)
        .map_err(|e| AppError::Io(format!("恢复数据库失败: {e}")))?;
    // 清理 WAL/SHM，避免陈旧日志污染
    for suffix in ["-wal", "-shm"] {
        let p = cfg.db_path.with_extension(format!("sqlite3{suffix}"));
        let _ = fs::remove_file(p);
    }
    Ok(())
}

pub fn list_backups(cfg: &BackupConfig) -> AppResult<Vec<String>> {
    if !cfg.backup_dir.exists() {
        return Ok(vec![]);
    }
    let mut names: Vec<String> = fs::read_dir(&cfg.backup_dir)
        .map_err(|e| AppError::Io(format!("读取备份目录失败: {e}")))?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.ends_with(".sqlite3"))
        .collect();
    names.sort();
    names.reverse();
    Ok(names)
}
