use sqlx::SqliteConnection;

use crate::backend::persistence::error::PersistenceError;

/// The player's username, the name every adventure they create is signed with.
/// The table holds a single row; if it is somehow missing, it is created empty.
pub async fn get_username(conn: &mut SqliteConnection) -> Result<String, PersistenceError> {
    let row: Option<(String,)> = sqlx::query_as("SELECT username FROM player LIMIT 1")
        .fetch_optional(&mut *conn)
        .await?;

    match row {
        Some((username,)) => Ok(username),
        None => {
            sqlx::query("INSERT INTO player (username) VALUES ('')")
                .execute(&mut *conn)
                .await?;
            Ok(String::new())
        }
    }
}

pub async fn set_username(
    conn: &mut SqliteConnection,
    username: &str,
) -> Result<(), PersistenceError> {
    let updated = sqlx::query("UPDATE player SET username = ?1")
        .bind(username)
        .execute(&mut *conn)
        .await?
        .rows_affected();

    if updated == 0 {
        sqlx::query("INSERT INTO player (username) VALUES (?1)")
            .bind(username)
            .execute(&mut *conn)
            .await?;
    }

    Ok(())
}
