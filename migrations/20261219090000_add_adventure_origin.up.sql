-- Where an adventure came from, so the hub can keep locally built stories
-- apart from the seeded/imported ones without guessing from provenance.
ALTER TABLE adventure
    ADD COLUMN origin TEXT NOT NULL DEFAULT 'created'
        CHECK (origin IN ('created', 'seeded', 'imported'));

UPDATE adventure
SET origin = 'seeded'
WHERE title IN ('The Ghost Light', 'The Last Crossing');
