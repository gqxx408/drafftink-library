//! 测试辅助：每个测试用独立 PostgreSQL schema 隔离，避免互相污染、可重复运行。
//! 需设置 TEST_DATABASE_URL（CI 用 service 容器），未设置时回退默认本机 podman PG。

use postgres::Client;

pub struct TestDb {
    pub client: Client,
    schema: String,
}

impl TestDb {
    /// 建一个全新 schema 并在其中应用全部迁移
    pub fn fresh() -> Self {
        let mut client = crate::db::connect_test()
            .expect("无法连接测试用 PostgreSQL，请确认 TEST_DATABASE_URL / podman PG 已启动");
        let schema = format!("t_{}", uuid::Uuid::new_v4().simple());
        client
            .batch_execute(&format!("CREATE SCHEMA {schema}; SET search_path TO {schema};"))
            .expect("创建测试 schema 失败");
        client
            .batch_execute(include_str!("../migrations/v1__init.sql"))
            .expect("应用迁移失败");
        Self { client, schema }
    }

    pub fn exec(&mut self, sql: &str) {
        self.client.batch_execute(sql).expect("执行测试 SQL 失败");
    }
}

impl Drop for TestDb {
    fn drop(&mut self) {
        let _ = self.client.batch_execute(&format!("DROP SCHEMA IF EXISTS {} CASCADE;", self.schema));
    }
}
