CREATE TABLE character_creation (
    character_id INTEGER PRIMARY KEY,
    data TEXT NOT NULL,
    FOREIGN KEY (character_id) REFERENCES character (character_id) ON DELETE CASCADE
);
