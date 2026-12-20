//! PostgreSQL 逻辑备份：pg_dump / pg_restore（设计文档 §6.3 / §10.3，PG 适配）
//! 保留最近 7 份，文件名含 RFC3339 UTC 时间戳（冒号替换为连字符以兼容 Windows）
//! 密码通过 PGPASSWORD 环境变量传递，不出现在命令行参数中（§6 错误信息不含密钥）

use crate::db;
use crate::error::{AppError, AppResult};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const BACKUP_KEEP: usize = 7;

pub struct BackupConfig {
    /// 数据目录（仅用于定位备份目录；PG 数据库本身在服务端）
    pub data_dir: PathBuf,
    pub backup_dir: PathBuf,
}

fn stamp() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H-%M-%S%.3fZ")
        .to_string()
}

/// 从 DATABASE_URL 解析出 pg_dump / pg_restore 需要的连接参数
/// 支持 key=value 形式（本项目默认）与 postgresql:// URI 形式
struct PgConn {
    host: String,
    port: String,
    user: String,
    password: String,
    dbname: String,
}

impl PgConn {
    fn from_url(url: &str) -> AppResult<Self> {
        let mut c = PgConn {
            host: "localhost".into(), port: "5432".into(),
            user: "postgres".into(), password: String::new(), dbname: "postgres".into(),
        };
        let trimmed = url.trim();
        if trimmed.starts_with("postgresql://") || trimmed.starts_with("postgres://") {
            // URI: postgresql://user:pass@host:port/db
            let rest = &trimmed[trimmed.find("://").unwrap() + 3..];
            let (userinfo, tail) = rest.split_once('@').unwrap_or((rest, ""));
            let (user, pass) = userinfo.split_once(':').unwrap_or((userinfo, ""));
            c.user = user.into();
            c.password = pass.into();
            let (hostport, db) = tail.split_once('/').unwrap_or((tail, "postgres"));
            let (host, port) = hostport.split_once(':').unwrap_or((hostport, "5432"));
            c.host = host.into();
            c.port = port.into();
            if !db.is_empty() { c.dbname = db.split('?').next().unwrap_or(db).into(); }
        } else {
            for part in trimmed.split_whitespace() {
                if let Some((k, v)) = part.split_once('=') {
                    match k {
                        "host" => c.host = v.into(),
                        "port" => c.port = v.into(),
                        "user" => c.user = v.into(),
                        "password" => c.password = v.into(),
                        "dbname" | "database" => c.dbname = v.into(),
                        _ => {}
                    }
                }
            }
        }
        Ok(c)
    }
}

/// 逻辑备份：pg_dump -Fc 输出自定义格式（可压缩、可 pg_restore）
pub fn backup(cfg: &BackupConfig) -> AppResult<PathBuf> {
    fs::create_dir_all(&cfg.backup_dir)
        .map_err(|e| AppError::Io(format!("创建备份目录失败: {e}")))?;

    let name = format!("library-{}.dump", stamp());
    let dest = cfg.backup_dir.join(name);
    let conn = PgConn::from_url(&db::database_url())?;

    let output = Command::new("pg_dump")
        .args(["-Fc", "-h", &conn.host, "-p", &conn.port, "-U", &conn.user, "-d", &conn.dbname,
               "-f", &dest.to_string_lossy()])
        .env("PGPASSWORD", &conn.password)
        .output()
        .map_err(|e| AppError::Io(format!("执行 pg_dump 失败（请确认已安装 PostgreSQL 客户端工具）: {e}")))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).to_string();
        return Err(AppError::Io(format!("pg_dump 失败: {}", db::safe_url(&err))));
    }
    // 空文件视为失败
    if fs::metadata(&dest).map(|m| m.len()).unwrap_or(0) == 0 {
        let _ = fs::remove_file(&dest);
        return Err(AppError::Io("pg_dump 产出为空".into()));
    }

    prune(&cfg.backup_dir)?;
    Ok(dest)
}

/// 保留最近 N 份，删除更旧的
fn prune(dir: &Path) -> AppResult<()> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| AppError::Io(format!("读取备份目录失败: {e}")))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("dump"))
        .collect();
    files.sort();
    if files.len() > BACKUP_KEEP {
        for old in &files[..files.len() - BACKUP_KEEP] {
            let _ = fs::remove_file(old);
        }
    }
    Ok(())
}

/// 从指定备份恢复：先备份当前库，再 pg_restore --clean（恢复后建议重启应用）
pub fn restore(cfg: &BackupConfig, from: &Path) -> AppResult<()> {
    if !from.exists() {
        return Err(AppError::Io("备份文件不存在".into()));
    }
    backup(cfg)?; // 恢复前先保命
    let conn = PgConn::from_url(&db::database_url())?;

    let output = Command::new("pg_restore")
        .args(["--clean", "--if-exists", "-h", &conn.host, "-p", &conn.port,
               "-U", &conn.user, "-d", &conn.dbname, &from.to_string_lossy()])
        .env("PGPASSWORD", &conn.password)
        .output()
        .map_err(|e| AppError::Io(format!("执行 pg_restore 失败（请确认已安装 PostgreSQL 客户端工具）: {e}")))?;

    // pg_restore 对已存在对象会返回警告但退出码可能为 0；仅当完全失败时报错
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).to_string();
        if !err.contains("WARNING") {
            return Err(AppError::Io(format!("pg_restore 失败: {}", db::safe_url(&err))));
        }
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
        .filter(|n| n.ends_with(".dump"))
        .collect();
    names.sort();
    names.reverse();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_key_value_url() {
        let c = PgConn::from_url("host=db.example port=5433 user=alice password=secret dbname=lib").unwrap();
        assert_eq!(c.host, "db.example");
        assert_eq!(c.port, "5433");
        assert_eq!(c.user, "alice");
        assert_eq!(c.password, "secret");
        assert_eq!(c.dbname, "lib");
    }

    #[test]
    fn parse_uri_url() {
        let c = PgConn::from_url("postgresql://alice:secret@db.example:5433/lib").unwrap();
        assert_eq!(c.host, "db.example");
        assert_eq!(c.port, "5433");
        assert_eq!(c.user, "alice");
        assert_eq!(c.password, "secret");
        assert_eq!(c.dbname, "lib");
    }

    #[test]
    fn parse_defaults() {
        let c = PgConn::from_url("host=localhost user=myuser password=mypassword dbname=mydb").unwrap();
        assert_eq!(c.port, "5432");
        assert_eq!(c.dbname, "mydb");
    }
}
