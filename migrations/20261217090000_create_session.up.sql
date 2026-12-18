-- A session is one playthrough of an adventure. The original tables hold the
-- authored, initial state; the session_* tables hold the mutable per-session
-- state. Starting a session copies the originals into these tables (see the
-- application layer); resetting one deletes the session rows and copies again.
CREATE TABLE session
(
    id           TEXT NOT NULL PRIMARY KEY,
    adventure_id TEXT NOT NULL REFERENCES adventure (id) ON DELETE CASCADE,
    session_name TEXT NOT NULL,
    created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),

    CONSTRAINT session_id_is_uuid CHECK (length(id) = 36),
    CONSTRAINT session_name_not_blank CHECK (length(trim(session_name)) > 0)
);

CREATE TRIGGER session_touch_updated_at
    AFTER UPDATE ON session
    FOR EACH ROW
    WHEN NEW.updated_at = OLD.updated_at
BEGIN
    UPDATE session
    SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
    WHERE id = OLD.id;
END;

-- session_act mirrors act plus the live act progress (running_digest,
-- digested_up_to_seq, last_closure_score) that act no longer carries.
CREATE TABLE session_act
(
    id                 TEXT    NOT NULL,
    session_id         TEXT    NOT NULL REFERENCES session (id) ON DELETE CASCADE,
    adventure_id       TEXT    NOT NULL REFERENCES adventure (id) ON DELETE CASCADE,
    ordinal            INTEGER NOT NULL,
    goal               TEXT    NOT NULL,
    trigger            TEXT,
    status             TEXT    NOT NULL,
    index_line         TEXT,
    digest             TEXT,
    running_digest     TEXT,
    digested_up_to_seq INTEGER NOT NULL DEFAULT 0,
    from_seq           INTEGER DEFAULT 0,
    to_seq             INTEGER DEFAULT 0,
    last_closure_score INTEGER NOT NULL DEFAULT 0,
    created_at         TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at         TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),

    PRIMARY KEY (session_id, id),
    CONSTRAINT session_act_id_is_uuid CHECK (length(id) = 36),
    CONSTRAINT session_act_goal_not_blank CHECK (length(trim(goal)) > 0),
    CONSTRAINT session_act_status_known
        CHECK (status IN ('unstarted', 'active', 'resolved', 'failed', 'bypassed')),
    CONSTRAINT session_act_span_ordered CHECK (to_seq = 0 OR to_seq >= from_seq),
    CONSTRAINT session_act_last_closure_range
        CHECK (last_closure_score >= 0 AND last_closure_score <= 5)
);

CREATE INDEX session_act_session_ordinal_idx ON session_act (session_id, ordinal);

CREATE TRIGGER session_act_touch_updated_at
    AFTER UPDATE ON session_act
    FOR EACH ROW
    WHEN NEW.updated_at = OLD.updated_at
BEGIN
    UPDATE session_act
    SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
    WHERE session_id = OLD.session_id AND id = OLD.id;
END;

-- session_character mirrors character plus the per-beat pose that character no
-- longer carries. Traits and tags stay on the authored character tables.
CREATE TABLE session_character
(
    id                        TEXT    NOT NULL,
    session_id                TEXT    NOT NULL REFERENCES session (id) ON DELETE CASCADE,
    adventure_id              TEXT    NOT NULL REFERENCES adventure (id) ON DELETE CASCADE,
    name                      TEXT    NOT NULL,
    gender                    TEXT    NOT NULL,
    headline                  TEXT    NOT NULL DEFAULT '',
    backstory                 TEXT    NOT NULL DEFAULT '',
    lore                      TEXT    NOT NULL DEFAULT '',
    appearance                TEXT    NULL,
    appearance_current_body   TEXT    NULL,
    appearance_current_outfit TEXT    NOT NULL DEFAULT '',
    appearance_current_pose   TEXT    NULL,
    relations                 TEXT    NOT NULL DEFAULT '[]',
    loras                     TEXT    NOT NULL DEFAULT '[]',
    message_example           TEXT    NULL,
    status                    TEXT    NOT NULL DEFAULT 'present',
    is_player                 INTEGER NOT NULL DEFAULT 0,
    created_at                TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at                TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),

    PRIMARY KEY (session_id, id),
    CONSTRAINT session_character_id_is_uuid CHECK (length(id) = 36),
    CONSTRAINT session_character_name_not_blank CHECK (length(trim(name)) > 0),
    CONSTRAINT session_character_status_known
        CHECK (status IN ('present', 'away', 'unavailable')),
    CONSTRAINT session_character_is_player_is_bool CHECK (is_player IN (0, 1))
);

CREATE INDEX session_character_session_name_idx
    ON session_character (session_id, name);

CREATE TRIGGER session_character_touch_updated_at
    AFTER UPDATE ON session_character
    FOR EACH ROW
    WHEN NEW.updated_at = OLD.updated_at
BEGIN
    UPDATE session_character
    SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
    WHERE session_id = OLD.session_id AND id = OLD.id;
END;

-- session_state mirrors state: the single live snapshot, now scoped to a session.
CREATE TABLE session_state
(
    id                   TEXT NOT NULL,
    session_id           TEXT NOT NULL REFERENCES session (id) ON DELETE CASCADE,
    adventure_id         TEXT NOT NULL REFERENCES adventure (id) ON DELETE CASCADE,
    day                  TEXT NOT NULL DEFAULT "unknown",
    place                TEXT NOT NULL DEFAULT "unknown",
    place_description    TEXT NOT NULL DEFAULT "unknown",
    characters_present   TEXT NOT NULL DEFAULT "[]",
    open_threads         TEXT NOT NULL DEFAULT "[]",
    character_conditions TEXT NOT NULL DEFAULT "[]",
    updated_at           TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),

    PRIMARY KEY (session_id, id),
    CONSTRAINT session_state_id_is_uuid CHECK (length(id) = 36)
);

CREATE TRIGGER session_state_touch_updated_at
    AFTER UPDATE ON session_state
    FOR EACH ROW
    WHEN NEW.updated_at = OLD.updated_at
BEGIN
    UPDATE session_state
    SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
    WHERE session_id = OLD.session_id AND id = OLD.id;
END;

-- session_fact mirrors fact: one json snapshot per session, replaced whole.
CREATE TABLE session_fact
(
    id           TEXT NOT NULL,
    session_id   TEXT NOT NULL REFERENCES session (id) ON DELETE CASCADE,
    adventure_id TEXT NOT NULL REFERENCES adventure (id) ON DELETE CASCADE,
    facts        TEXT NOT NULL DEFAULT "[]",
    updated_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),

    PRIMARY KEY (session_id, id),
    CONSTRAINT session_fact_id_is_uuid CHECK (length(id) = 36)
);

CREATE TRIGGER session_fact_touch_updated_at
    AFTER UPDATE ON session_fact
    FOR EACH ROW
    WHEN NEW.updated_at = OLD.updated_at
BEGIN
    UPDATE session_fact
    SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
    WHERE session_id = OLD.session_id AND id = OLD.id;
END;

-- session_message mirrors message: the append-only conversation log, now scoped
-- to a session. seq restarts per session; no updated_at, like message.
CREATE TABLE session_message
(
    seq          INTEGER NOT NULL,
    session_id   TEXT    NOT NULL REFERENCES session (id) ON DELETE CASCADE,
    adventure_id TEXT    NOT NULL REFERENCES adventure (id) ON DELETE CASCADE,
    character_id TEXT    NULL REFERENCES character (id) ON DELETE SET NULL,
    narrator_id  TEXT    NULL REFERENCES narrator (id) ON DELETE SET NULL,
    text         TEXT    NOT NULL,
    ooc          INTEGER NOT NULL DEFAULT 0,
    created_at   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),

    PRIMARY KEY (session_id, seq),
    CONSTRAINT session_message_text_not_blank CHECK (length(trim(text)) > 0),
    CONSTRAINT session_message_ooc_is_bool CHECK (ooc IN (0, 1))
);
