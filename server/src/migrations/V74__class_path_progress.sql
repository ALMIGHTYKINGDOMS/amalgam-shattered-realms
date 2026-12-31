ALTER TABLE character_class_path ADD COLUMN unlocked TEXT NOT NULL DEFAULT '';
ALTER TABLE character_class_path ADD COLUMN points INTEGER NOT NULL DEFAULT 0;
ALTER TABLE character_class_path ADD COLUMN spent_points INTEGER NOT NULL DEFAULT 0;
ALTER TABLE character_class_path ADD COLUMN claimed_points INTEGER NOT NULL DEFAULT 0;
ALTER TABLE character_class_path ADD COLUMN slots TEXT NOT NULL DEFAULT '';
