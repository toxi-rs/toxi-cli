//! `toxi new --orm sqlx`: plain sqlx on SQLite, no toxi-db.

pub const DEPS: &str = r#"
# The data layer: plain sqlx on SQLite. Add "postgres" or "mysql" to the
# features and change the URL to switch. 0.8 is the line toxi-db uses, so
# turning toxi's `database` feature on later links one SQLite, not two.
sqlx = { version = "0.8", default-features = false, features = ["runtime-tokio", "sqlite", "macros", "migrate"] }
thiserror = "2"
"#;

pub const TOML: &str = r#"
[database]
# Read by the app and handed to sqlx-cli as DATABASE_URL.
url = "sqlite://data.db?mode=rwc"

[migrations]
# `toxi migrate run|revert|status` and `toxi generate migration` call
# sqlx-cli. The app also runs pending migrations when it starts.
tool = "sqlx"
"#;

pub const UP: &str = "CREATE TABLE widgets (\n    id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,\n    name TEXT NOT NULL UNIQUE\n);\n";
pub const DOWN: &str = "DROP TABLE widgets;\n";

pub const MAIN: &str = r#"// Entry point. sqlx is the data layer, toxi the HTTP layer.

use sqlx::sqlite::{SqlitePool, SqlitePoolOptions};
use sqlx::pool::PoolConnection;
use sqlx::Sqlite;
use toxi::prelude::*;

#[derive(Serialize, sqlx::FromRow)]
struct Widget {
    id: i64,
    name: String,
}

#[derive(Deserialize)]
struct NewWidget {
    name: String,
}

#[derive(Debug, thiserror::Error)]
enum AppError {
    #[error(transparent)]
    Db(#[from] sqlx::Error),
}

impl From<AppError> for Error {
    fn from(err: AppError) -> Self {
        match &err {
            AppError::Db(sqlx::Error::RowNotFound) => Error::NotFound("no such widget".into()),
            AppError::Db(sqlx::Error::Database(e)) if e.is_unique_violation() => {
                Error::with_status(StatusCode::CONFLICT, err)
            }
            _ => Error::internal(err),
        }
    }
}

/// One connection out of the pool in router state.
struct Conn(PoolConnection<Sqlite>);

impl FromRequest for Conn {
    async fn from_request(req: &mut Request) -> Result<Self> {
        let State(pool) = State::<SqlitePool>::from_request(req).await?;
        Ok(Conn(pool.acquire().await.map_err(AppError::from)?))
    }
}

async fn list(mut conn: Conn) -> Result<Response, AppError> {
    let rows: Vec<Widget> = sqlx::query_as("SELECT id, name FROM widgets ORDER BY id")
        .fetch_all(&mut *conn.0)
        .await?;
    Ok(Response::json(rows))
}

async fn show(mut conn: Conn, Path(id): Path<i64>) -> Result<Response, AppError> {
    let w: Widget = sqlx::query_as("SELECT id, name FROM widgets WHERE id = ?")
        .bind(id)
        .fetch_one(&mut *conn.0)
        .await?;
    Ok(Response::json(w))
}

async fn create(mut conn: Conn, Json(new): Json<NewWidget>) -> Result<Response, AppError> {
    let w: Widget = sqlx::query_as("INSERT INTO widgets (name) VALUES (?) RETURNING id, name")
        .bind(new.name)
        .fetch_one(&mut *conn.0)
        .await?;
    Ok(Response::json(w).with_status(StatusCode::CREATED))
}

// All or nothing: one bad name and none are kept.
async fn create_many(State(pool): State<SqlitePool>, Json(batch): Json<Vec<NewWidget>>) -> Result<Response, AppError> {
    let mut tx = pool.begin().await?;
    let mut rows = Vec::new();
    for new in batch {
        let w: Widget = sqlx::query_as("INSERT INTO widgets (name) VALUES (?) RETURNING id, name")
            .bind(new.name)
            .fetch_one(&mut *tx)
            .await?;
        rows.push(w);
    }
    tx.commit().await?;
    Ok(Response::json(rows).with_status(StatusCode::CREATED))
}

async fn remove(mut conn: Conn, Path(id): Path<i64>) -> Result<Response, AppError> {
    let done = sqlx::query("DELETE FROM widgets WHERE id = ?")
        .bind(id)
        .execute(&mut *conn.0)
        .await?;
    if done.rows_affected() == 0 {
        return Err(sqlx::Error::RowNotFound.into());
    }
    Ok(Response::no_content())
}

async fn health() -> Response {
    Response::json_val(json!({"status": "ok"}))
}

#[tokio::main]
async fn main() -> Result<()> {
    let config = Config::load().map_err(Error::internal)?;
    let url = config.var_or("DATABASE_URL", config.database.url.clone());

    let pool = SqlitePoolOptions::new().connect(&url).await.map_err(Error::internal)?;
    sqlx::migrate!("./migrations").run(&pool).await.map_err(Error::internal)?;

    let mut app = Application::new(config);
    let r = app.router_mut();
    r.with_state(pool);
    r.get("/health", health);
    r.get("/widgets", list);
    r.post("/widgets", create);
    r.post("/widgets/batch", create_many);
    r.get("/widgets/:id", show);
    r.delete("/widgets/:id", remove);

    println!("Server running on http://{}:{}", app.config().server.host, app.config().server.port);
    app.run().await
}
"#;
