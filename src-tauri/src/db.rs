//! PostgreSQL 连接配置（设计文档 §6 的 PG 适配）
//! 默认连接本机 podman 的 postgres:17（myuser/mypassword/mydb），
//! 可用 DATABASE_URL 覆盖；测试用 TEST_DATABASE_URL 覆盖。

use crate::error::{AppError, AppResult};
use postgres::{Client, Config, NoTls};

pub const DEFAULT_DATABASE_URL: &str =
    "host=localhost port=5432 user=myuser password=mypassword dbname=mydb";

/// 运行期连接串：优先环境变量 DATABASE_URL
pub fn database_url() -> String {
    std::env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.into())
}

/// 测试连接串：优先 TEST_DATABASE_URL，否则默认库
pub fn test_database_url() -> String {
    std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.into())
}

pub fn connect() -> AppResult<Client> {
    connect_url(&database_url())
}

pub fn connect_test() -> AppResult<Client> {
    connect_url(&test_database_url())
}

fn connect_url(url: &str) -> AppResult<Client> {
    let config: Config = url.parse().map_err(|e| AppError::Config(format!("数据库 URL 无效: {e}")))?;
    config
        .connect(NoTls)
        .map_err(|e| {
            let mut detail = e.to_string();
            let mut src: Option<&(dyn std::error::Error + 'static)> = std::error::Error::source(&e);
            while let Some(s) = src {
                detail.push_str(&format!(" <- {}", s));
                src = s.source();
            }
            AppError::Db(format!("连接 PostgreSQL 失败: {detail} (url={})", safe_url(url)))
        })
}

/// 脱敏后的连接串（日志用，不含密码）
pub fn safe_url(url: &str) -> String {
    // 支持 key=value 形式：把 password=xxx 替换为 password=***
    let mut out = Vec::new();
    for part in url.split_whitespace() {
        if let Some(v) = part.strip_prefix("password=") {
            out.push(format!("password={}", if v.is_empty() { "" } else { "***" }));
        } else if part.starts_with("postgresql://") || part.starts_with("postgres://") {
            // URI 形式：拆出用户信息
            out.push(redact_uri(part));
        } else {
            out.push(part.to_string());
        }
    }
    out.join(" ")
}

fn redact_uri(uri: &str) -> String {
    if let Some(scheme_end) = uri.find("://") {
        let rest = &uri[scheme_end + 3..];
        if let Some(at) = rest.find('@') {
            let userinfo = &rest[..at];
            let host = &rest[at..];
            let user = userinfo.split(':').next().unwrap_or("");
            return format!("{}://{}:***{}", &uri[..scheme_end], user, host);
        }
    }
    uri.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_parses_default_url() {
        let cfg: Config = DEFAULT_DATABASE_URL.parse().unwrap();
        assert_eq!(cfg.get_user(), Some("myuser"));
        assert_eq!(cfg.get_dbname(), Some("mydb"));
        assert_eq!(cfg.get_password().map(|p| String::from_utf8_lossy(p).to_string()), Some("mypassword".into()));
    }

    #[test]
    fn safe_url_hides_password() {
        let s = safe_url("host=localhost user=myuser password=mypassword dbname=mydb");
        assert!(!s.contains("mypassword"));
        assert!(s.contains("password=***"));
    }

    #[test]
    fn safe_url_hides_uri_password() {
        let s = safe_url("postgresql://myuser:mypassword@localhost:5432/mydb");
        assert!(!s.contains("mypassword"));
        assert!(s.contains("myuser:***"));
    }
}
