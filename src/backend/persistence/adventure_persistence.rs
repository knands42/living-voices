use crate::backend::domain::adventure::{
    AdventureOrigin, AdventureStatus, AdventureSummary, OngoingAdventure, Provenance,
};
use crate::backend::domain::character::{Character, CharacterStatus};
use crate::backend::domain::lora::Lora;
use crate::backend::domain::lore::Lore;
use crate::backend::domain::narrator::Narrator;
use crate::backend::persistence::db::{from_str_to_timestamp, from_str_to_uuid, parse_json_array};
use crate::backend::{
    domain::adventure::Adventure,
    persistence::{
        error::PersistenceError,
        tags::{ensure_tag, normalize},
    },
};

use sqlx::sqlite::SqliteRow;
use sqlx::{Error, FromRow, Row, SqliteConnection};
use uuid::Uuid;

// TODO: Let sqlx parse & implement the trait FromRow using #[sqlx(FromRow]
struct AdventureRow {
    id: String,
    title: String,
    headline: String,
    tone: String,
    author: String,
    license: Option<String>,
    status: String,
    origin: String,
    adventure_tags: String,
    created_at: String,
    updated_at: String,
}

impl FromRow<'_, SqliteRow> for AdventureRow {
    fn from_row(row: &SqliteRow) -> Result<AdventureRow, sqlx::Error> {
        Ok(Self {
            id: row.get("id"),
            title: row.get("title"),
            headline: row.get("headline"),
            tone: row.get("tone"),
            author: row.get("author"),
            license: row.get("license"),
            status: row.get("status"),
            origin: row.get("origin"),
            adventure_tags: row
                .try_get("adventure_tags")
                .ok()
                .flatten()
                .unwrap_or_default(),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
        })
    }
}

struct OngoingRow {
    adventure: AdventureRow,
    session_id: String,
    session_name: String,
    current_act: i64,
    total_acts: i64,
}

impl FromRow<'_, SqliteRow> for OngoingRow {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            adventure: AdventureRow::from_row(row)?,
            session_id: row.get("session_id"),
            session_name: row.get("session_name"),
            current_act: row.get("current_act"),
            total_acts: row.get("total_acts"),
        })
    }
}

impl TryFrom<OngoingRow> for OngoingAdventure {
    type Error = PersistenceError;
    fn try_from(value: OngoingRow) -> Result<Self, Self::Error> {
        let summary = AdventureSummary::try_from(value.adventure)?;
        let session_id = from_str_to_uuid(&value.session_id)?;
        let last_played = summary.updated_at;

        Ok(OngoingAdventure::new(
            session_id,
            value.session_name,
            summary,
            value.current_act as usize,
            value.total_acts as usize,
            last_played,
        ))
    }
}

impl TryFrom<AdventureRow> for AdventureSummary {
    type Error = PersistenceError;
    fn try_from(value: AdventureRow) -> Result<Self, Self::Error> {
        let parsed_id = from_str_to_uuid(&value.id)?;
        let parsed_created_at = from_str_to_timestamp(&value.created_at)?;
        let parsed_updated_at = from_str_to_timestamp(&value.updated_at)?;
        let tags = parse_json_array(Some(value.adventure_tags.as_str()))?;
        let normalized_tags: Vec<String> = tags.iter().map(|tag| normalize(tag)).collect();

        Ok(AdventureSummary::new(
            parsed_id,
            value.title,
            value.headline,
            value.tone,
            AdventureStatus::from_str(&value.status),
            normalized_tags,
            parsed_created_at,
            parsed_updated_at,
        )
        .with_provenance(Provenance {
            author: value.author,
            license: value.license,
        })
        .with_origin(AdventureOrigin::from_str(&value.origin)))
    }
}

struct FullAdventureRow {
    adventure_id: String,
    adventure_title: String,
    adventure_headline: String,
    adventure_tone: String,
    adventure_author: String,
    adventure_license: Option<String>,
    adventure_status: String,
    adventure_origin: String,
    adventure_created_at: String,
    adventure_updated_at: String,
    adventure_tags: String,
    adventure_lore: String,
    lore_id: String,
    character_id: String,
    character_name: String,
    character_gender: String,
    character_description: String,
    character_backstory: String,
    character_lore: String,
    character_appearance: Option<String>,
    character_appearance_current_body: Option<String>,
    character_appearance_current_outfit: String,
    character_status: String,
    character_is_player: bool,
    character_tags: String,
    character_traits: String,
    character_relations: String,
    character_loras: String,
    character_message_example: Option<String>,
    narrator_id: String,
    narrator_name: String,
    narrator_instructions: String,
}

impl FromRow<'_, SqliteRow> for FullAdventureRow {
    fn from_row(row: &'_ SqliteRow) -> Result<Self, Error> {
        Ok(Self {
            adventure_id: row.get("adventure_id"),
            adventure_title: row.get("adventure_title"),
            adventure_headline: row.get("adventure_headline"),
            adventure_tone: row.get("adventure_tone"),
            adventure_author: row.get("adventure_author"),
            adventure_license: row.get("adventure_license"),
            adventure_status: row.get("adventure_status"),
            adventure_origin: row.get("adventure_origin"),
            adventure_created_at: row.get("adventure_created_at"),
            adventure_updated_at: row.get("adventure_updated_at"),
            adventure_tags: row.get("adventure_tags"),
            adventure_lore: row.get("adventure_lore"),
            lore_id: row.get("lore_id"),
            character_id: row.get("character_id"),
            character_name: row.get("character_name"),
            character_gender: row.get("character_gender"),
            character_description: row.get("character_description"),
            character_backstory: row.get("character_backstory"),
            character_lore: row.get("character_lore"),
            character_appearance: row.get("character_appearance"),
            character_appearance_current_body: row.get("character_appearance_current_body"),
            character_appearance_current_outfit: row.get("character_appearance_current_outfit"),
            character_status: row.get("character_status"),
            character_is_player: row.get::<bool, _>("character_is_player"),
            character_tags: row.get("character_tags"),
            character_traits: row.get("character_traits"),
            character_relations: row.get("character_relations"),
            character_loras: row.get("character_loras"),
            character_message_example: row.get("character_message_example"),
            narrator_id: row.get("narrator_id"),
            narrator_name: row.get("narrator_name"),
            narrator_instructions: row.get("narrator_instructions"),
        })
    }
}

fn parse_loras(value: &str) -> Vec<Lora> {
    serde_json::from_str(value).unwrap_or_else(|err| {
        log::warn!("could not read the character's loras: {err}");
        Vec::new()
    })
}

fn character_from_row(value: &FullAdventureRow) -> Result<Character, PersistenceError> {
    let character_id_uuid = from_str_to_uuid(value.character_id.as_str())?;
    let adventure_id_uuid = from_str_to_uuid(value.adventure_id.as_str())?;
    let character_tags = parse_json_array(Some(value.character_tags.as_str()))?;
    let character_traits = parse_json_array(Some(value.character_traits.as_str()))?;
    let character_relations = parse_json_array(Some(value.character_relations.as_str()))?;

    let mut character = Character::new(
        character_id_uuid,
        value.character_name.clone(),
        value.character_gender.clone(),
        adventure_id_uuid,
        value.character_description.clone(),
        value.character_backstory.clone(),
        CharacterStatus::from(value.character_status.clone()),
        value.character_is_player,
    );
    character.appearance = value.character_appearance.clone();
    character.lore = value.character_lore.clone();
    character.loras = parse_loras(&value.character_loras);
    character.appearance_current_body = value.character_appearance_current_body.clone();
    character.appearance_current_outfit = value.character_appearance_current_outfit.clone();
    character.message_example = value.character_message_example.clone();

    character_tags
        .iter()
        .for_each(|tag| character.add_tag(tag.clone()));
    character_traits
        .iter()
        .for_each(|trait_| character.add_trait(trait_.clone()));
    character_relations
        .iter()
        .for_each(|relation| character.add_relation(relation.clone()));

    Ok(character)
}

impl TryFrom<FullAdventureRow> for Adventure {
    type Error = PersistenceError;
    fn try_from(value: FullAdventureRow) -> Result<Self, Self::Error> {
        let adventure_id_uuid = from_str_to_uuid(value.adventure_id.as_str())?;
        let narrator_id_uuid = from_str_to_uuid(value.narrator_id.as_str())?;
        let lore_id_uuid = from_str_to_uuid(value.lore_id.as_str())?;
        let adventure_created_at_utc = from_str_to_timestamp(value.adventure_created_at.as_str())?;
        let adventure_updated_at_utc = from_str_to_timestamp(value.adventure_updated_at.as_str())?;

        let character = character_from_row(&value)?;

        let narrator = Narrator::new(
            narrator_id_uuid,
            adventure_id_uuid,
            value.narrator_name.clone(),
            value.narrator_instructions.clone(),
        );

        let lore_texts = parse_json_array(Some(value.adventure_lore.as_str()))?;
        let lore = Lore::new(lore_id_uuid, lore_texts.join("\n"));

        let mut new_adventure = Adventure::new(
            adventure_id_uuid,
            value.adventure_title.clone(),
            value.adventure_headline.clone(),
            narrator,
            value.adventure_tone.clone(),
            lore,
            AdventureStatus::from_str(&value.adventure_status),
            adventure_created_at_utc,
            adventure_updated_at_utc,
        );

        let adventure_tags = parse_json_array(Some(value.adventure_tags.as_str()))?;
        let normalized_tags: Vec<String> =
            adventure_tags.iter().map(|tag| normalize(tag)).collect();

        new_adventure.add_tags(normalized_tags);
        new_adventure.add_character(character);
        new_adventure = new_adventure
            .with_provenance(Provenance {
                author: value.adventure_author,
                license: value.adventure_license,
            })
            .with_origin(AdventureOrigin::from_str(&value.adventure_origin));

        Ok(new_adventure)
    }
}

pub async fn insert_adventure(
    conn: &mut SqliteConnection,
    id: Uuid,
    title: &str,
    headline: &str,
    tone: &str,
    author: &str,
    tags: Vec<String>,
) -> Result<AdventureSummary, PersistenceError> {
    let adventure_row: AdventureRow = sqlx::query_as(
        "INSERT INTO adventure (id, title, headline, tone, author)
         VALUES (?1, ?2, ?3, ?4, ?5)
         RETURNING *",
    )
    .bind(id.to_string())
    .bind(title)
    .bind(headline)
    .bind(tone)
    .bind(author)
    .fetch_one(&mut *conn)
    .await?;

    for tag in &tags {
        ensure_tag(conn, tag).await?;
        attach_tag(conn, id, tag).await?;
    }

    let summary = AdventureSummary::try_from(adventure_row)?;
    Ok(summary)
}

macro_rules! adventure_select {
    ($condition:literal) => {
        concat!(
            r#"
SELECT a.id                      AS adventure_id,
       a.title                   AS adventure_title,
       a.headline                AS adventure_headline,
       a.tone                    AS adventure_tone,
       a.author                  AS adventure_author,
       a.license                 AS adventure_license,
       a.status                  AS adventure_status,
       a.origin                  AS adventure_origin,
       a.created_at              AS adventure_created_at,
       a.updated_at              AS adventure_updated_at,
       COALESCE(at.tags, '[]')   AS adventure_tags,
       COALESCE(l.lore, '[]')    AS adventure_lore,
       l.lore_id                 AS lore_id,
       c.id                      AS character_id,
       c.name                    AS character_name,
       c.gender                  AS character_gender,
       c.headline                AS character_description,
       c.backstory               AS character_backstory,
       c.lore                    AS character_lore,
       c.appearance              AS character_appearance,
       c.appearance_current_body AS character_appearance_current_body,
       c.appearance_current_outfit AS character_appearance_current_outfit,
       c.status                  AS character_status,
       c.is_player               AS character_is_player,
       COALESCE(ctag.tags, '[]') AS character_tags,
       COALESCE(ct.trait, '[]')  AS character_traits,
       c.relations               AS character_relations,
       c.loras                   AS character_loras,
       c.message_example         AS character_message_example,
       n.id                      AS narrator_id,
       n.name                    AS narrator_name,
       n.instructions            AS narrator_instructions
FROM adventure AS a
         LEFT JOIN (SELECT adventure_id,
                           json_group_array(tag) AS tags
                    FROM adventure_tag GROUP BY adventure_id) AS at
                   ON at.adventure_id = a.id
         LEFT JOIN (SELECT adventure_id,
                           json_group_array(text) AS lore,
                           MIN(id) AS lore_id
                    FROM lore GROUP BY adventure_id) AS l
                   ON l.adventure_id = a.id
         LEFT JOIN character AS c ON c.adventure_id = a.id
         LEFT JOIN (SELECT character_id,
                           json_group_array(tag) AS tags
                    FROM character_tag GROUP BY character_id) AS ctag
                   ON ctag.character_id = c.id
         LEFT JOIN (SELECT character_id,
                           json_group_array(value) AS trait
                    FROM character_trait GROUP BY character_id) AS ct
                   ON ct.character_id = c.id
         LEFT JOIN narrator AS n ON n.adventure_id = a.id
WHERE "#,
            $condition,
            r#"
ORDER BY a.updated_at DESC, c.name DESC
"#
        )
    };
}

pub async fn find_adventure_by_title(
    conn: &mut SqliteConnection,
    title: &str,
) -> Result<Option<Adventure>, PersistenceError> {
    fetch_adventure(
        conn,
        adventure_select!(
            "a.id = (SELECT id FROM adventure WHERE lower(trim(title)) = lower(trim(?1)) \
             ORDER BY updated_at DESC LIMIT 1)"
        ),
        title,
    )
    .await
}

pub async fn get_adventure_title_variant_if_taken(
    conn: &mut SqliteConnection,
    requested: &str,
) -> Result<String, PersistenceError> {
    let base = requested.trim();
    let titles: Vec<String> = sqlx::query_scalar(
        r#"
SELECT title
FROM adventure
WHERE lower(trim(title)) = lower(trim(?1))
   OR lower(trim(title)) LIKE lower(trim(?1)) || ' v%'
"#,
    )
    .bind(base)
    .fetch_all(&mut *conn)
    .await?;

    let base_lower = base.to_lowercase();
    let mut exact = false;
    let mut highest = 1;

    for title in titles {
        let normalized = title.trim().to_lowercase();

        if normalized == base_lower {
            exact = true;
        } else if let Some(number) = variant_number(&base_lower, &normalized) {
            highest = highest.max(number);
        }
    }

    if !exact {
        return Ok(base.to_string());
    }

    Ok(format!("{base} v{}", highest + 1))
}

fn variant_number(base_lower: &str, title_lower: &str) -> Option<u32> {
    let rest = title_lower.strip_prefix(base_lower)?.strip_prefix(" v")?;

    if rest.is_empty() || !rest.chars().all(|digit| digit.is_ascii_digit()) {
        return None;
    }

    rest.parse().ok()
}

async fn fetch_adventure(
    conn: &mut SqliteConnection,
    query: &'static str,
    bind: &str,
) -> Result<Option<Adventure>, PersistenceError> {
    let rows = sqlx::query_as::<_, FullAdventureRow>(query)
        .bind(bind)
        .fetch_all(&mut *conn)
        .await?;

    let mut rows = rows.into_iter();
    let Some(first) = rows.next() else {
        return Ok(None);
    };

    let mut adventure = Adventure::try_from(first)?;
    for row in rows {
        adventure.add_character(character_from_row(&row)?);
    }

    Ok(Some(adventure))
}

pub async fn get_adventure(
    conn: &mut SqliteConnection,
    adventure_id: Uuid,
) -> Result<Adventure, PersistenceError> {
    let id = adventure_id.to_string();
    fetch_adventure(conn, adventure_select!("a.id = ?1"), &id)
        .await?
        .ok_or_else(|| PersistenceError::Database(sqlx::Error::RowNotFound))
}

pub async fn get_adventure_for_session(
    conn: &mut SqliteConnection,
    adventure_id: Uuid,
    session_id: Uuid,
) -> Result<Adventure, PersistenceError> {
    let session_belongs: Option<String> =
        sqlx::query_scalar("SELECT id FROM session WHERE id = ?1 AND adventure_id = ?2")
            .bind(session_id.to_string())
            .bind(adventure_id.to_string())
            .fetch_optional(&mut *conn)
            .await?;
    if session_belongs.is_none() {
        return Err(PersistenceError::Database(sqlx::Error::RowNotFound));
    }

    let mut adventure = get_adventure(conn, adventure_id).await?;
    let appearances =
        crate::backend::persistence::session_persistence::get_session_character_appearance(
            conn, session_id,
        )
        .await?;
    for character in &mut adventure.characters {
        if let Some(appearance) = appearances.get(&character.id) {
            character.appearance_current_body = appearance.body.clone();
            character.appearance_current_pose = appearance.pose.clone();
        }
    }

    Ok(adventure)
}

pub async fn get_adventure_summaries(
    conn: &mut SqliteConnection,
) -> Result<Vec<AdventureSummary>, PersistenceError> {
    let rows = sqlx::query_as::<_, AdventureRow>(
        r#"
SELECT a.id,
       a.title,
       a.headline,
       a.tone,
       a.author,
       a.license,
       a.status,
       a.origin,
       a.created_at,
       a.updated_at,
       COALESCE(at.tags, '[]') AS adventure_tags
FROM adventure AS a
LEFT JOIN (SELECT adventure_id,
                  json_group_array(tag) AS tags
           FROM adventure_tag
           GROUP BY adventure_id) AS at
  ON at.adventure_id = a.id
ORDER BY a.updated_at DESC
LIMIT 10
"#,
    )
    .fetch_all(&mut *conn)
    .await?;

    let mut adventures = Vec::with_capacity(rows.len());
    for row in rows {
        adventures.push(AdventureSummary::try_from(row)?)
    }

    Ok(adventures)
}

pub async fn get_ongoing_adventures(
    conn: &mut SqliteConnection,
) -> Result<Vec<OngoingAdventure>, PersistenceError> {
    let rows = sqlx::query_as::<_, OngoingRow>(
        r#"
SELECT a.id,
       a.title,
       a.headline,
       a.tone,
       a.author,
       a.license,
       a.status,
       a.origin,
       a.created_at,
       a.updated_at,
       COALESCE(at.tags, '[]') AS adventure_tags,
       s.id AS session_id,
       s.session_name,
       active.ordinal AS current_act,
       (SELECT COUNT(*) FROM session_act WHERE session_id = s.id) AS total_acts
FROM session AS s
JOIN adventure AS a
  ON a.id = s.adventure_id
JOIN session_act AS active
  ON active.session_id = s.id AND active.status = 'active'
LEFT JOIN (SELECT adventure_id,
                  json_group_array(tag) AS tags
           FROM adventure_tag
           GROUP BY adventure_id) AS at
  ON at.adventure_id = a.id
ORDER BY s.updated_at DESC
"#,
    )
    .fetch_all(&mut *conn)
    .await?;

    rows.into_iter().map(OngoingAdventure::try_from).collect()
}

pub async fn attach_tag(
    conn: &mut SqliteConnection,
    adventure_id: Uuid,
    tag: &str,
) -> Result<(), PersistenceError> {
    sqlx::query("INSERT OR IGNORE INTO adventure_tag (adventure_id, tag) VALUES (?1, ?2)")
        .bind(adventure_id.to_string())
        .bind(normalize(tag))
        .execute(conn)
        .await?;

    Ok(())
}

pub async fn delete_adventure(
    conn: &mut SqliteConnection,
    adventure_id: Uuid,
) -> Result<(), PersistenceError> {
    let id = adventure_id.to_string();

    sqlx::query("DELETE FROM character WHERE adventure_id = ?1")
        .bind(&id)
        .execute(&mut *conn)
        .await?;

    let result = sqlx::query("DELETE FROM adventure WHERE id = ?1")
        .bind(&id)
        .execute(&mut *conn)
        .await?;

    if result.rows_affected() == 0 {
        return Err(PersistenceError::Database(sqlx::Error::RowNotFound));
    }

    Ok(())
}

pub async fn update_adventure_status(
    conn: &mut SqliteConnection,
    adventure_id: Uuid,
    status: AdventureStatus,
) -> Result<(), PersistenceError> {
    sqlx::query("UPDATE adventure SET status = ?1 WHERE id = ?2")
        .bind(status.as_str())
        .bind(adventure_id.to_string())
        .execute(conn)
        .await?;

    Ok(())
}

pub async fn update_adventure(
    conn: &mut SqliteConnection,
    adventure: &Adventure,
) -> Result<(), PersistenceError> {
    sqlx::query(
        "UPDATE adventure SET title = ?1, headline = ?2, tone = ?3, status = ?4, author = ?5, license = ?6, origin = ?7 WHERE id = ?8",
    )
    .bind(&adventure.title)
    .bind(&adventure.headline)
    .bind(&adventure.tone)
    .bind(adventure.status.as_str())
    .bind(&adventure.provenance.author)
    .bind(&adventure.provenance.license)
    .bind(adventure.origin.as_str())
    .bind(adventure.id.to_string())
    .execute(&mut *conn)
    .await?;

    // TODO: This will move out when narrator manager exists
    sqlx::query("UPDATE narrator SET name = ?1, instructions = ?2 WHERE adventure_id = ?3")
        .bind(&adventure.narrator.name)
        .bind(&adventure.narrator.instructions)
        .bind(adventure.id.to_string())
        .execute(&mut *conn)
        .await?;

    sqlx::query("UPDATE lore SET text = ?1 WHERE adventure_id = ?2")
        .bind(&adventure.lore.text)
        .bind(adventure.id.to_string())
        .execute(&mut *conn)
        .await?;

    Ok(())
}
