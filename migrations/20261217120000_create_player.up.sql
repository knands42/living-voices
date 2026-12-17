-- The player is the person holding the install, not a per-adventure character.
-- One row, holding only the username for now; adventures point at it through
-- adventure.author.
CREATE TABLE player
(
    username TEXT NOT NULL DEFAULT ''
);

INSERT INTO player (username) VALUES ('');
