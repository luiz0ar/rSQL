-- Reference seed script for rSQL SQL Server test fixtures (also applied idempotently by integration tests).
IF DB_ID(N'rsql_test') IS NULL
BEGIN
    CREATE DATABASE [rsql_test];
END;
GO

USE [rsql_test];
GO

IF OBJECT_ID(N'dbo.users', N'U') IS NULL
BEGIN
    CREATE TABLE dbo.users (
        id INT IDENTITY(1,1) PRIMARY KEY,
        name NVARCHAR(100) NOT NULL,
        bio NVARCHAR(MAX) NULL,
        avatar VARBINARY(32) NULL
    );

    INSERT INTO dbo.users (name, bio, avatar) VALUES
        (N'Ana', N'Engineer', 0xDEADBEEF),
        (N'Bruno', NULL, NULL),
        (N'', N'', 0x);
END;
GO

IF OBJECT_ID(N'dbo.big_table', N'U') IS NULL
BEGIN
    CREATE TABLE dbo.big_table (
        id INT PRIMARY KEY,
        n INT NOT NULL
    );

    WITH seq AS (
        SELECT 1 AS n
        UNION ALL
        SELECT n + 1 FROM seq WHERE n < 1500
    )
    INSERT INTO dbo.big_table (id, n)
    SELECT n, n FROM seq
    OPTION (MAXRECURSION 2000);
END;
GO
