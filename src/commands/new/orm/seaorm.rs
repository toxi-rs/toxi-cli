//! `toxi new --orm seaorm`: SeaORM on SQLite with its own migration crate.

pub const DEPS: &str = r#"
# The data layer: SeaORM on SQLite. Add "sqlx-postgres" or "sqlx-mysql"
# and change the URL to switch. 1.1 sits on sqlx 0.8, the line toxi-db
# uses, so turning toxi's `database` feature on later links one SQLite.
sea-orm = { version = "1.1", default-features = false, features = ["sqlx-sqlite", "runtime-tokio-rustls", "macros"] }
migration = { path = "migration" }
thiserror = "2"
"#;

pub const TOML: &str = r#"
[database]
# Read by the app and by the migration crate as DATABASE_URL.
url = "sqlite://data.db?mode=rwc"

[migrations]
# `toxi migrate run|revert|status` and `toxi generate migration` run the
# migration crate in ./migration. The app also runs pending migrations
# when it starts.
tool = "sea-orm"
"#;

pub const MIGRATION_CARGO: &str = r#"[package]
name = "migration"
version = "0.1.0"
edition = "2021"
publish = false

[lib]
path = "src/lib.rs"

[dependencies]
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
sea-orm-migration = { version = "1.1", default-features = false, features = ["cli", "runtime-tokio-rustls", "sqlx-sqlite"] }
"#;

pub const MIGRATION_LIB: &str = r#"pub use sea_orm_migration::prelude::*;

mod m20250101_000001_create_widgets;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![Box::new(m20250101_000001_create_widgets::Migration)]
    }
}
"#;

pub const MIGRATION_MAIN: &str = r#"use sea_orm_migration::prelude::*;

#[tokio::main]
async fn main() {
    cli::run_cli(migration::Migrator).await;
}
"#;

pub const MIGRATION_FIRST: &str = r#"use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Widgets::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(Widgets::Id).integer().not_null().auto_increment().primary_key())
                    .col(ColumnDef::new(Widgets::Name).string().not_null().unique_key())
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.drop_table(Table::drop().table(Widgets::Table).to_owned()).await
    }
}

#[derive(DeriveIden)]
enum Widgets {
    Table,
    Id,
    Name,
}
"#;

pub const ENTITY: &str = r#"use sea_orm::entity::prelude::*;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize)]
#[sea_orm(table_name = "widgets")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    #[sea_orm(unique)]
    pub name: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
"#;

pub const MAIN: &str = r#"// Entry point. SeaORM is the data layer, toxi the HTTP layer.

mod widget;

use migration::{Migrator, MigratorTrait};
use sea_orm::{ActiveModelTrait, Database, DatabaseConnection, DbErr, EntityTrait, QueryOrder, Set, TransactionTrait};
use toxi::prelude::*;

#[derive(Deserialize)]
struct NewWidget {
    name: String,
}

#[derive(Debug, thiserror::Error)]
enum AppError {
    #[error("no such widget")]
    NotFound,
    #[error(transparent)]
    Db(#[from] DbErr),
}

impl From<AppError> for Error {
    fn from(err: AppError) -> Self {
        match &err {
            AppError::NotFound => Error::NotFound(err.to_string()),
            AppError::Db(e) if matches!(e.sql_err(), Some(sea_orm::SqlErr::UniqueConstraintViolation(_))) => {
                Error::with_status(StatusCode::CONFLICT, err)
            }
            _ => Error::internal(err),
        }
    }
}

/// The connection out of router state. SeaORM pools inside it, so a
/// clone is cheap.
struct Db(DatabaseConnection);

impl FromRequest for Db {
    async fn from_request(req: &mut Request) -> Result<Self> {
        let State(conn) = State::<DatabaseConnection>::from_request(req).await?;
        Ok(Db(conn))
    }
}

async fn list(Db(db): Db) -> Result<Response, AppError> {
    let rows = widget::Entity::find().order_by_asc(widget::Column::Id).all(&db).await?;
    Ok(Response::json(rows))
}

async fn show(Db(db): Db, Path(id): Path<i32>) -> Result<Response, AppError> {
    let w = widget::Entity::find_by_id(id).one(&db).await?.ok_or(AppError::NotFound)?;
    Ok(Response::json(w))
}

async fn create(Db(db): Db, Json(new): Json<NewWidget>) -> Result<Response, AppError> {
    let w = widget::ActiveModel { name: Set(new.name), ..Default::default() }
        .insert(&db)
        .await?;
    Ok(Response::json(w).with_status(StatusCode::CREATED))
}

// All or nothing: one bad name and none are kept.
async fn create_many(Db(db): Db, Json(batch): Json<Vec<NewWidget>>) -> Result<Response, AppError> {
    let tx = db.begin().await?;
    let mut rows = Vec::new();
    for new in batch {
        let w = widget::ActiveModel { name: Set(new.name), ..Default::default() }
            .insert(&tx)
            .await?;
        rows.push(w);
    }
    tx.commit().await?;
    Ok(Response::json(rows).with_status(StatusCode::CREATED))
}

async fn remove(Db(db): Db, Path(id): Path<i32>) -> Result<Response, AppError> {
    let done = widget::Entity::delete_by_id(id).exec(&db).await?;
    if done.rows_affected == 0 {
        return Err(AppError::NotFound);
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

    let db = Database::connect(&url).await.map_err(Error::internal)?;
    Migrator::up(&db, None).await.map_err(Error::internal)?;

    let mut app = Application::new(config);
    let r = app.router_mut();
    r.with_state(db);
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
