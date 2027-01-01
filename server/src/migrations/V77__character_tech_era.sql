CREATE TABLE character_tech_era (
    character_id INTEGER NOT NULL PRIMARY KEY,
    data TEXT NOT NULL,
    FOREIGN KEY (character_id) REFERENCES character (character_id) ON DELETE CASCADE
);
