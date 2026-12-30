-- Rows with NULL, empty text, and binary bytes
CREATE TABLE users (
  id SERIAL PRIMARY KEY,
  name VARCHAR(100) NULL,
  bio TEXT NULL,
  avatar BYTEA NULL
);

INSERT INTO users (name, bio, avatar) VALUES
  ('Ana', 'texto', E'\\xDEADBEEF'),
  ('Bruno', NULL, NULL),
  ('', '', NULL);

-- 1500 rows, to test the 1000-row limit
CREATE TABLE big_table (
  id SERIAL PRIMARY KEY,
  n INT NOT NULL
);

INSERT INTO big_table (n)
SELECT generate_series(1, 1500);
