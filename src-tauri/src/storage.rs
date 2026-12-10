use rusqlite::{params, Connection, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use crate::crypto::CredentialCipher;

fn encrypt_option(cipher: &CredentialCipher, value: &Option<String>) -> Option<String> {
    value.as_ref().map(|plain| {
        if plain.is_empty() {
            String::new()
        } else if CredentialCipher::is_encrypted(plain) {
            plain.clone()
        } else {
            cipher.encrypt(plain)
        }
    })
}

fn decrypt_option(cipher: &CredentialCipher, value: Option<String>) -> Option<String> {
    value.map(|stored| {
        if stored.is_empty() {
            String::new()
        } else if CredentialCipher::is_encrypted(&stored) {
            cipher.decrypt(&stored)
        } else {
            stored
        }
    })
}

fn transform_providers_json_keys(
    cipher: &CredentialCipher,
    raw_json: &str,
    encrypt: bool,
) -> String {
    let Ok(mut val) = serde_json::from_str::<serde_json::Value>(raw_json) else {
        return raw_json.to_string();
    };
    if let Some(arr) = val.as_array_mut() {
        for item in arr {
            if let Some(obj) = item.as_object_mut() {
                if let Some(key_val) = obj.get("api_key").and_then(|v| v.as_str()) {
                    let next = if encrypt {
                        if key_val.is_empty() || CredentialCipher::is_encrypted(key_val) {
                            key_val.to_string()
                        } else {
                            cipher.encrypt(key_val)
                        }
                    } else if CredentialCipher::is_encrypted(key_val) {
                        cipher.decrypt(key_val)
                    } else {
                        key_val.to_string()
                    };
                    obj.insert("api_key".to_string(), serde_json::Value::String(next));
                }
            }
        }
    }
    serde_json::to_string(&val).unwrap_or_else(|_| raw_json.to_string())
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ServerRecord {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_type: String,
    pub credential: Option<String>,
    pub passphrase: Option<String>,
    pub group_name: Option<String>,
    pub tags: Option<String>,
    pub jump_host_id: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct WorkspaceRecord {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub host_ids: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TaskRecord {
    pub id: String,
    pub workspace_id: String,
    pub prompt: String,
    pub status: String,
    pub plan_json: Option<String>,
    pub result_json: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SnippetRecord {
    pub id: String,
    pub name: String,
    pub command: String,
    pub category: String,
    pub description: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChatHistoryRecord {
    pub id: String,
    pub session_key: String,
    pub payload_json: String,
    pub created_at: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChatConversationRecord {
    pub id: String,
    pub scope_key: String,
    pub title: String,
    pub message_count: usize,
    pub created_at: i64,
    pub updated_at: i64,
}

pub struct StorageManager {
    db_path: PathBuf,
}

impl StorageManager {
    pub fn new() -> Self {
        let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
        let old_dir = base.join("ai-terminal");
        let new_dir = base.join("tini-terminal");

        let dir = if new_dir.exists() {
            new_dir
        } else if old_dir.exists() {
            let _ = fs::rename(&old_dir, &new_dir);
            if new_dir.exists() {
                new_dir
            } else {
                old_dir
            }
        } else {
            new_dir
        };

        if !dir.exists() {
            let _ = fs::create_dir_all(&dir);
        }
        let db_path = dir.join("terminal_data.db");
        let manager = Self { db_path };
        if let Err(e) = manager.init_db() {
            eprintln!("[Storage] Database initialization error: {}", e);
        }
        manager
    }

    fn get_connection(&self) -> Result<Connection> {
        Connection::open(&self.db_path)
    }

    fn cipher(&self) -> CredentialCipher {
        CredentialCipher::new()
    }

    fn init_db(&self) -> Result<()> {
        let conn = self.get_connection()?;
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS servers (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                host TEXT NOT NULL,
                port INTEGER NOT NULL,
                username TEXT NOT NULL,
                auth_type TEXT NOT NULL,
                credential TEXT,
                passphrase TEXT,
                group_name TEXT,
                tags TEXT,
                jump_host_id TEXT,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS history_logs (
                id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS chat_history (
                id TEXT PRIMARY KEY,
                session_key TEXT NOT NULL,
                payload_json TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_chat_history_key
            ON chat_history(session_key, created_at);

            CREATE TABLE IF NOT EXISTS chat_conversations (
                id TEXT PRIMARY KEY,
                scope_key TEXT NOT NULL,
                title TEXT NOT NULL,
                message_count INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_chat_conversations_scope
            ON chat_conversations(scope_key, updated_at DESC);

            CREATE TABLE IF NOT EXISTS snippets (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                command TEXT NOT NULL,
                category TEXT NOT NULL,
                description TEXT,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS workspaces (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS workspace_hosts (
                workspace_id TEXT NOT NULL,
                host_id TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                PRIMARY KEY (workspace_id, host_id)
            );

            CREATE TABLE IF NOT EXISTS tasks (
                id TEXT PRIMARY KEY,
                workspace_id TEXT NOT NULL,
                prompt TEXT NOT NULL,
                status TEXT NOT NULL,
                plan_json TEXT,
                result_json TEXT,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );
            ",
        )?;

        let ws_count: i64 = conn
            .query_row("SELECT count(*) FROM workspaces", [], |r| r.get(0))
            .unwrap_or(0);

        if ws_count == 0 {
            let now = chrono::Utc::now().timestamp_millis();
            let _ = conn.execute(
                "INSERT INTO workspaces (id, name, description, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params!["ws-default-prod", "Production (生产集群)", "核心生产服务器集群", now, now],
            );
            let _ = conn.execute(
                "INSERT INTO workspaces (id, name, description, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params!["ws-default-staging", "Staging (预发集群)", "预发布与测试验证环境", now, now],
            );
        }

        let has_danger: i64 = conn
            .query_row(
                "SELECT count(*) FROM settings WHERE key = 'danger_level'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

        if has_danger == 0 {
            let _ = conn.execute(
                "INSERT INTO settings (key, value) VALUES ('danger_level', 'high')",
                [],
            );
        }

        // 兼容迁移：将旧版直接按 scope_key 存储的 chat_history 自动登记为历史会话条目
        self.migrate_legacy_chat_history(&conn)?;

        Ok(())
    }

    fn migrate_legacy_chat_history(&self, conn: &Connection) -> Result<()> {
        let mut stmt = conn.prepare(
            "SELECT h.session_key, COUNT(*) AS cnt, MIN(h.created_at), MAX(h.created_at)
             FROM chat_history h
             LEFT JOIN chat_conversations c ON c.id = h.session_key
             WHERE c.id IS NULL
             GROUP BY h.session_key",
        )?;
        let legacy_rows: Vec<(String, i64, i64, i64)> = stmt
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })?
            .filter_map(|r| r.ok())
            .collect();

        for (session_key, cnt, min_ts, max_ts) in legacy_rows {
            if cnt <= 0 {
                continue;
            }
            let title = self
                .extract_conversation_title(conn, &session_key)
                .unwrap_or_else(|| "历史对话".to_string());
            let _ = conn.execute(
                "INSERT OR IGNORE INTO chat_conversations (id, scope_key, title, message_count, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![session_key, session_key, title, cnt, min_ts, max_ts],
            );
        }
        Ok(())
    }

    fn extract_conversation_title(&self, conn: &Connection, session_key: &str) -> Option<String> {
        let mut stmt = conn
            .prepare(
                "SELECT payload_json FROM chat_history WHERE session_key = ?1 ORDER BY created_at ASC LIMIT 10",
            )
            .ok()?;
        let rows = stmt
            .query_map(params![session_key], |row| row.get::<_, String>(0))
            .ok()?;
        for raw in rows.flatten() {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                if val.get("role").and_then(|v| v.as_str()) == Some("user") {
                    if let Some(content) = val.get("content").and_then(|v| v.as_str()) {
                        let single_line: String = content
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ");
                        if !single_line.is_empty() {
                            let truncated: String = single_line.chars().take(36).collect();
                            return Some(truncated);
                        }
                    }
                }
            }
        }
        None
    }

    pub fn list_servers(&self) -> Result<Vec<ServerRecord>> {
        let conn = self.get_connection()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, host, port, username, auth_type, credential, passphrase, group_name, tags, jump_host_id, created_at FROM servers ORDER BY created_at DESC",
        )?;

        let cipher = self.cipher();
        let rows = stmt.query_map([], |row| {
            let credential: Option<String> = row.get(6)?;
            let passphrase: Option<String> = row.get(7)?;
            Ok(ServerRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                host: row.get(2)?,
                port: row.get(3)?,
                username: row.get(4)?,
                auth_type: row.get(5)?,
                credential: decrypt_option(&cipher, credential),
                passphrase: decrypt_option(&cipher, passphrase),
                group_name: row.get(8)?,
                tags: row.get(9)?,
                jump_host_id: row.get(10)?,
                created_at: row.get(11)?,
            })
        })?;

        let mut list = Vec::new();
        for r in rows {
            if let Ok(server) = r {
                list.push(server);
            }
        }
        Ok(list)
    }

    pub fn save_server(&self, server: &ServerRecord) -> Result<()> {
        let conn = self.get_connection()?;
        let cipher = self.cipher();
        let credential = encrypt_option(&cipher, &server.credential);
        let passphrase = encrypt_option(&cipher, &server.passphrase);

        conn.execute(
            "
            INSERT INTO servers (id, name, host, port, username, auth_type, credential, passphrase, group_name, tags, jump_host_id, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                host = excluded.host,
                port = excluded.port,
                username = excluded.username,
                auth_type = excluded.auth_type,
                credential = excluded.credential,
                passphrase = excluded.passphrase,
                group_name = excluded.group_name,
                tags = excluded.tags,
                jump_host_id = excluded.jump_host_id;
            ",
            params![
                server.id,
                server.name,
                server.host,
                server.port,
                server.username,
                server.auth_type,
                credential,
                passphrase,
                server.group_name,
                server.tags,
                server.jump_host_id,
                server.created_at,
            ],
        )?;
        Ok(())
    }

    pub fn delete_server(&self, id: &str) -> Result<()> {
        let conn = self.get_connection()?;
        conn.execute("DELETE FROM servers WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn get_settings(&self) -> Result<HashMap<String, String>> {
        let conn = self.get_connection()?;
        let cipher = self.cipher();
        let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
        let rows = stmt.query_map([], |row| {
            let k: String = row.get(0)?;
            let v: String = row.get(1)?;
            Ok((k, v))
        })?;

        let mut map = HashMap::new();
        for r in rows {
            if let Ok((k, v)) = r {
                let decrypted = if k == "ai_api_key" {
                    cipher.decrypt(&v)
                } else if k == "ai_providers_json" {
                    transform_providers_json_keys(&cipher, &v, false)
                } else {
                    v
                };
                map.insert(k, decrypted);
            }
        }
        Ok(map)
    }

    pub fn save_settings(&self, settings: &HashMap<String, String>) -> Result<()> {
        let mut conn = self.get_connection()?;
        let cipher = self.cipher();
        let tx = conn.transaction()?;
        for (k, v) in settings {
            let stored = if k == "ai_api_key" {
                cipher.encrypt(v)
            } else if k == "ai_providers_json" {
                transform_providers_json_keys(&cipher, v, true)
            } else {
                v.clone()
            };
            tx.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![k, stored],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    // ---------------- 快捷命令片段 ----------------

    pub fn list_snippets(&self) -> Result<Vec<SnippetRecord>> {
        let conn = self.get_connection()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, command, category, description, created_at FROM snippets ORDER BY category ASC, created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(SnippetRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                command: row.get(2)?,
                category: row.get(3)?,
                description: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;
        let mut list = Vec::new();
        for r in rows {
            if let Ok(item) = r {
                list.push(item);
            }
        }
        Ok(list)
    }

    pub fn save_snippet(&self, snippet: &SnippetRecord) -> Result<()> {
        let conn = self.get_connection()?;
        conn.execute(
            "INSERT INTO snippets (id, name, command, category, description, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                command = excluded.command,
                category = excluded.category,
                description = excluded.description",
            params![
                snippet.id,
                snippet.name,
                snippet.command,
                snippet.category,
                snippet.description,
                snippet.created_at,
            ],
        )?;
        Ok(())
    }

    pub fn delete_snippet(&self, id: &str) -> Result<()> {
        let conn = self.get_connection()?;
        conn.execute("DELETE FROM snippets WHERE id = ?1", params![id])?;
        Ok(())
    }

    // ---------------- AI 对话历史持久化 ----------------

    pub fn load_chat_history(&self, session_key: &str, limit: usize) -> Result<Vec<String>> {
        let conn = self.get_connection()?;
        let mut stmt = conn.prepare(
            "SELECT payload_json FROM (
                SELECT payload_json, created_at FROM chat_history
                WHERE session_key = ?1
                ORDER BY created_at DESC LIMIT ?2
             ) ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map(params![session_key, limit as i64], |row| row.get(0))?;
        let mut list = Vec::new();
        for r in rows {
            if let Ok(json) = r {
                list.push(json);
            }
        }
        Ok(list)
    }

    pub fn save_chat_history(&self, session_key: &str, messages: &[ChatHistoryRecord]) -> Result<()> {
        let mut conn = self.get_connection()?;
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM chat_history WHERE session_key = ?1",
            params![session_key],
        )?;
        for rec in messages {
            tx.execute(
                "INSERT INTO chat_history (id, session_key, payload_json, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![rec.id, session_key, rec.payload_json, rec.created_at],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn clear_chat_history(&self, session_key: &str) -> Result<()> {
        let mut conn = self.get_connection()?;
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM chat_history WHERE session_key = ?1",
            params![session_key],
        )?;
        tx.execute(
            "DELETE FROM chat_conversations WHERE id = ?1",
            params![session_key],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn list_chat_conversations(
        &self,
        scope_key: &str,
        limit: usize,
    ) -> Result<Vec<ChatConversationRecord>> {
        let conn = self.get_connection()?;
        let mut stmt = conn.prepare(
            "SELECT id, scope_key, title, message_count, created_at, updated_at
             FROM chat_conversations
             WHERE scope_key = ?1
             ORDER BY updated_at DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![scope_key, limit as i64], |row| {
            let count: i64 = row.get(3)?;
            Ok(ChatConversationRecord {
                id: row.get(0)?,
                scope_key: row.get(1)?,
                title: row.get(2)?,
                message_count: count.max(0) as usize,
                created_at: row.get(4)?,
                updated_at: row.get(5)?,
            })
        })?;
        let mut list = Vec::new();
        for r in rows {
            if let Ok(item) = r {
                list.push(item);
            }
        }
        Ok(list)
    }

    pub fn save_chat_conversation(
        &self,
        conversation: &ChatConversationRecord,
        messages: &[ChatHistoryRecord],
    ) -> Result<()> {
        let mut conn = self.get_connection()?;
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO chat_conversations (id, scope_key, title, message_count, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
                scope_key = excluded.scope_key,
                title = excluded.title,
                message_count = excluded.message_count,
                updated_at = excluded.updated_at",
            params![
                conversation.id,
                conversation.scope_key,
                conversation.title,
                messages.len() as i64,
                conversation.created_at,
                conversation.updated_at,
            ],
        )?;
        tx.execute(
            "DELETE FROM chat_history WHERE session_key = ?1",
            params![conversation.id],
        )?;
        for rec in messages {
            tx.execute(
                "INSERT INTO chat_history (id, session_key, payload_json, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![rec.id, conversation.id, rec.payload_json, rec.created_at],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_chat_conversation(&self, conversation_id: &str) -> Result<()> {
        self.clear_chat_history(conversation_id)
    }

    // ---------------- 工作区与任务 ----------------

    pub fn list_workspaces(&self) -> Result<Vec<WorkspaceRecord>> {
        let conn = self.get_connection()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, description, created_at, updated_at FROM workspaces ORDER BY created_at ASC",
        )?;

        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })?;

        let mut list = Vec::new();
        for r in rows {
            if let Ok((id, name, description, created_at, updated_at)) = r {
                let host_ids = self.get_workspace_hosts(&id).unwrap_or_default();
                list.push(WorkspaceRecord {
                    id,
                    name,
                    description,
                    host_ids,
                    created_at,
                    updated_at,
                });
            }
        }
        Ok(list)
    }

    pub fn save_workspace(&self, ws: &WorkspaceRecord) -> Result<()> {
        let conn = self.get_connection()?;
        conn.execute(
            "INSERT INTO workspaces (id, name, description, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                description = excluded.description,
                updated_at = excluded.updated_at",
            params![ws.id, ws.name, ws.description, ws.created_at, ws.updated_at],
        )?;

        self.set_workspace_hosts(&ws.id, &ws.host_ids)?;
        Ok(())
    }

    pub fn delete_workspace(&self, id: &str) -> Result<()> {
        let mut conn = self.get_connection()?;
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM workspaces WHERE id = ?1", params![id])?;
        tx.execute(
            "DELETE FROM workspace_hosts WHERE workspace_id = ?1",
            params![id],
        )?;
        tx.execute("DELETE FROM tasks WHERE workspace_id = ?1", params![id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn get_workspace_hosts(&self, workspace_id: &str) -> Result<Vec<String>> {
        let conn = self.get_connection()?;
        let mut stmt = conn.prepare(
            "SELECT host_id FROM workspace_hosts WHERE workspace_id = ?1 ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map(params![workspace_id], |row| row.get(0))?;
        let mut list = Vec::new();
        for r in rows {
            if let Ok(host_id) = r {
                list.push(host_id);
            }
        }
        Ok(list)
    }

    pub fn set_workspace_hosts(&self, workspace_id: &str, host_ids: &[String]) -> Result<()> {
        let mut conn = self.get_connection()?;
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM workspace_hosts WHERE workspace_id = ?1",
            params![workspace_id],
        )?;
        let now = chrono::Utc::now().timestamp_millis();
        for hid in host_ids {
            tx.execute(
                "INSERT OR IGNORE INTO workspace_hosts (workspace_id, host_id, created_at) VALUES (?1, ?2, ?3)",
                params![workspace_id, hid, now],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_tasks(&self, workspace_id: Option<&str>) -> Result<Vec<TaskRecord>> {
        let conn = self.get_connection()?;
        let mut list = Vec::new();
        if let Some(ws_id) = workspace_id {
            let mut stmt = conn.prepare(
                "SELECT id, workspace_id, prompt, status, plan_json, result_json, created_at, updated_at
                 FROM tasks WHERE workspace_id = ?1 ORDER BY created_at DESC LIMIT 50",
            )?;
            let rows = stmt.query_map(params![ws_id], |row| {
                Ok(TaskRecord {
                    id: row.get(0)?,
                    workspace_id: row.get(1)?,
                    prompt: row.get(2)?,
                    status: row.get(3)?,
                    plan_json: row.get(4)?,
                    result_json: row.get(5)?,
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            })?;
            for r in rows {
                if let Ok(item) = r {
                    list.push(item);
                }
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, workspace_id, prompt, status, plan_json, result_json, created_at, updated_at
                 FROM tasks ORDER BY created_at DESC LIMIT 50",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(TaskRecord {
                    id: row.get(0)?,
                    workspace_id: row.get(1)?,
                    prompt: row.get(2)?,
                    status: row.get(3)?,
                    plan_json: row.get(4)?,
                    result_json: row.get(5)?,
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            })?;
            for r in rows {
                if let Ok(item) = r {
                    list.push(item);
                }
            }
        }
        Ok(list)
    }

    pub fn save_task(&self, task: &TaskRecord) -> Result<()> {
        let conn = self.get_connection()?;
        conn.execute(
            "INSERT INTO tasks (id, workspace_id, prompt, status, plan_json, result_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                status = excluded.status,
                plan_json = excluded.plan_json,
                result_json = excluded.result_json,
                updated_at = excluded.updated_at",
            params![
                task.id,
                task.workspace_id,
                task.prompt,
                task.status,
                task.plan_json,
                task.result_json,
                task.created_at,
                task.updated_at
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_storage_crud_and_api_key_encryption() {
        let temp_dir =
            std::env::temp_dir().join(format!("ai_terminal_test_{}", std::process::id()));
        let _ = fs::create_dir_all(&temp_dir);
        let db_path = temp_dir.join("test.db");
        let storage = StorageManager {
            db_path: db_path.clone(),
        };
        storage.init_db().expect("init_db should succeed");

        let mut settings = HashMap::new();
        settings.insert("ai_model".to_string(), "deepseek-reasoner".to_string());
        settings.insert("ai_api_key".to_string(), "sk-secret-key-123".to_string());
        settings.insert(
            "ai_providers_json".to_string(),
            r#"[{"id":"p1","api_key":"sk-provider-456"}]"#.to_string(),
        );
        storage
            .save_settings(&settings)
            .expect("save_settings should succeed");

        // 直接查数据库验证已加密落盘
        let conn = Connection::open(&db_path).unwrap();
        let raw_key: String = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'ai_api_key'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(CredentialCipher::is_encrypted(&raw_key));

        // 业务读取自动解密还原
        let loaded_settings = storage.get_settings().expect("get_settings should succeed");
        assert_eq!(loaded_settings.get("ai_api_key").unwrap(), "sk-secret-key-123");
        assert!(loaded_settings
            .get("ai_providers_json")
            .unwrap()
            .contains("sk-provider-456"));

        let server = ServerRecord {
            id: "test-srv-1".to_string(),
            name: "Test Prod".to_string(),
            host: "10.0.0.1".to_string(),
            port: 22,
            username: "root".to_string(),
            auth_type: "key".to_string(),
            credential: Some("/root/.ssh/id_rsa".to_string()),
            passphrase: None,
            group_name: Some("生产集群".to_string()),
            tags: Some("test,prod".to_string()),
            jump_host_id: None,
            created_at: 1700000000,
        };
        storage.save_server(&server).expect("save_server should succeed");
        assert_eq!(storage.list_servers().unwrap().len(), 1);
        storage.delete_server("test-srv-1").unwrap();
        assert_eq!(storage.list_servers().unwrap().len(), 0);

        // 验证旧版 chat_history 自动迁移为历史会话及新会话 CRUD
        let legacy_msg = ChatHistoryRecord {
            id: "m-legacy-1".to_string(),
            session_key: "srv:legacy".to_string(),
            payload_json: r#"{"id":"m-legacy-1","role":"user","content":"检查 nginx 状态","timestamp":1700000100}"#.to_string(),
            created_at: 1700000100,
        };
        storage
            .save_chat_history("srv:legacy", &[legacy_msg])
            .expect("save legacy chat_history should succeed");
        storage.init_db().expect("re-init should migrate legacy");
        let migrated = storage
            .list_chat_conversations("srv:legacy", 20)
            .expect("list migrated conversations");
        assert_eq!(migrated.len(), 1);
        assert_eq!(migrated[0].id, "srv:legacy");
        assert_eq!(migrated[0].title, "检查 nginx 状态");

        let conv = ChatConversationRecord {
            id: "conv-1".to_string(),
            scope_key: "srv:1".to_string(),
            title: "排查磁盘占用".to_string(),
            message_count: 1,
            created_at: 1700000200,
            updated_at: 1700000300,
        };
        let msg = ChatHistoryRecord {
            id: "m-1".to_string(),
            session_key: "conv-1".to_string(),
            payload_json: r#"{"id":"m-1","role":"user","content":"排查磁盘占用","timestamp":1700000200}"#.to_string(),
            created_at: 1700000200,
        };
        storage
            .save_chat_conversation(&conv, &[msg])
            .expect("save_chat_conversation should succeed");
        let list = storage.list_chat_conversations("srv:1", 20).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "conv-1");
        assert_eq!(storage.load_chat_history("conv-1", 20).unwrap().len(), 1);

        storage.delete_chat_conversation("conv-1").unwrap();
        assert_eq!(storage.list_chat_conversations("srv:1", 20).unwrap().len(), 0);
        assert_eq!(storage.load_chat_history("conv-1", 20).unwrap().len(), 0);

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
