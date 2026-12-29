USE rsql_test;

-- Rows with NULL and empty text
CREATE TABLE users (
  id INT PRIMARY KEY AUTO_INCREMENT,
  name VARCHAR(100) NULL,
  bio TEXT NULL,
  avatar VARBINARY(16) NULL
);
INSERT INTO users (name, bio, avatar) VALUES
  ('Ana', 'texto', 0xDEADBEEF),
  ('Bruno', NULL, NULL),
  ('', '', NULL);

-- 1500 rows, to test the 1000-row limit
CREATE TABLE big_table (id INT PRIMARY KEY AUTO_INCREMENT, n INT NOT NULL);
SET SESSION cte_max_recursion_depth = 2000;
INSERT INTO big_table (n)
WITH RECURSIVE seq AS (
  SELECT 1 AS i UNION ALL SELECT i + 1 FROM seq WHERE i < 1500
) SELECT i FROM seq;

-- The test user must be able to connect and cancel its own query (KILL QUERY)
GRANT ALL ON rsql_test.* TO 'rsql'@'%';
