CREATE TABLE terrain_edit_cursor (
    character_id INTEGER NOT NULL,
    world_id TEXT NOT NULL,
    last_sequence INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (character_id, world_id)
);
