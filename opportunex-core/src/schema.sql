CREATE TABLE IF NOT EXISTS opportunity(
  id INTEGER PRIMARY KEY,
  url TEXT NOT NULL UNIQUE CHECK(length(url) > 8),
  title TEXT NOT NULL CHECK(length(title) > 0),
  organisation TEXT NOT NULL,
  body TEXT NOT NULL,
  deadline TEXT CHECK(deadline IS NULL OR deadline GLOB '????-??-??'),
  status TEXT NOT NULL DEFAULT 'active' CHECK(status IN('active','expiree','retiree')),
  checked_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS opportunity_deadline ON opportunity(status, deadline);
CREATE VIRTUAL TABLE IF NOT EXISTS opportunity_fts USING fts5(
  title, organisation, body, content='opportunity', content_rowid='id', tokenize='unicode61 remove_diacritics 2'
);
CREATE TRIGGER IF NOT EXISTS opportunity_ai AFTER INSERT ON opportunity BEGIN
  INSERT INTO opportunity_fts(rowid,title,organisation,body) VALUES(new.id,new.title,new.organisation,new.body);
END;
CREATE TRIGGER IF NOT EXISTS opportunity_ad AFTER DELETE ON opportunity BEGIN
  INSERT INTO opportunity_fts(opportunity_fts,rowid,title,organisation,body) VALUES('delete',old.id,old.title,old.organisation,old.body);
END;
CREATE TABLE IF NOT EXISTS source(
  id INTEGER PRIMARY KEY, name TEXT NOT NULL, url TEXT NOT NULL UNIQUE,
  added_at INTEGER NOT NULL, checked_at INTEGER, error TEXT
);
CREATE TABLE IF NOT EXISTS tracked(
  opportunity_id INTEGER PRIMARY KEY REFERENCES opportunity(id) ON DELETE CASCADE,
  status TEXT NOT NULL, note TEXT NOT NULL DEFAULT '', updated_at INTEGER NOT NULL
);
CREATE TRIGGER IF NOT EXISTS opportunity_au AFTER UPDATE OF title,organisation,body ON opportunity BEGIN
  INSERT INTO opportunity_fts(opportunity_fts,rowid,title,organisation,body) VALUES('delete',old.id,old.title,old.organisation,old.body);
  INSERT INTO opportunity_fts(rowid,title,organisation,body) VALUES(new.id,new.title,new.organisation,new.body);
END;
CREATE TABLE IF NOT EXISTS watch(
  id INTEGER PRIMARY KEY, rule TEXT NOT NULL, active INTEGER NOT NULL,
  created_at INTEGER NOT NULL, next_run INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS watch_run(
  id INTEGER PRIMARY KEY, name TEXT NOT NULL, at INTEGER NOT NULL,
  sources_read INTEGER NOT NULL, sources_failed INTEGER NOT NULL, found INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS alert(
  id INTEGER PRIMARY KEY, key TEXT NOT NULL UNIQUE, kind TEXT NOT NULL,
  opportunity_id INTEGER REFERENCES opportunity(id) ON DELETE CASCADE,
  title TEXT NOT NULL, detail TEXT NOT NULL, created_at INTEGER NOT NULL,
  seen INTEGER NOT NULL DEFAULT 0, notified INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS source_health(
  source_id INTEGER PRIMARY KEY REFERENCES source(id) ON DELETE CASCADE, failures INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS setting(
  key TEXT PRIMARY KEY, value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS consent(
  id INTEGER PRIMARY KEY, recipient TEXT NOT NULL, purpose TEXT NOT NULL,
  granted_at INTEGER NOT NULL, revoked_at INTEGER
);
CREATE TABLE IF NOT EXISTS donation(
  id TEXT PRIMARY KEY, amount INTEGER NOT NULL CHECK(amount BETWEEN 200 AND 500000),
  state TEXT NOT NULL, receipt TEXT, signature BLOB
);
