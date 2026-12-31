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
CREATE TABLE IF NOT EXISTS source_run(
  id INTEGER PRIMARY KEY, source_id INTEGER NOT NULL REFERENCES source(id) ON DELETE CASCADE,
  at INTEGER NOT NULL, code TEXT, found INTEGER NOT NULL, ms INTEGER
);
CREATE TABLE IF NOT EXISTS source_health(
  source_id INTEGER PRIMARY KEY REFERENCES source(id) ON DELETE CASCADE, failures INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS cv_file(
  id INTEGER PRIMARY KEY, name TEXT NOT NULL, added_at INTEGER NOT NULL, content BLOB NOT NULL
);
CREATE TABLE IF NOT EXISTS record(
  id INTEGER PRIMARY KEY, kind TEXT NOT NULL, title TEXT NOT NULL,
  opportunity_id INTEGER REFERENCES opportunity(id) ON DELETE SET NULL,
  data TEXT NOT NULL, updated_at INTEGER NOT NULL
);
CREATE VIRTUAL TABLE IF NOT EXISTS record_fts USING fts5(title, body, tokenize='unicode61 remove_diacritics 2');
CREATE TABLE IF NOT EXISTS document(
  id INTEGER PRIMARY KEY, title TEXT NOT NULL, category TEXT NOT NULL, file_name TEXT NOT NULL,
  version INTEGER NOT NULL, added_at INTEGER NOT NULL, expires TEXT, content BLOB NOT NULL
);
CREATE VIRTUAL TABLE IF NOT EXISTS document_fts USING fts5(title, body, tokenize='unicode61 remove_diacritics 2');
CREATE TABLE IF NOT EXISTS dossier(
  opportunity_id INTEGER PRIMARY KEY REFERENCES opportunity(id) ON DELETE CASCADE,
  submitted TEXT NOT NULL, due TEXT NOT NULL, verdict TEXT NOT NULL, reason TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS dossier_event(
  id INTEGER PRIMARY KEY, opportunity_id INTEGER NOT NULL REFERENCES opportunity(id) ON DELETE CASCADE,
  at INTEGER NOT NULL, kind TEXT NOT NULL, detail TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS attachment(
  opportunity_id INTEGER NOT NULL REFERENCES opportunity(id) ON DELETE CASCADE,
  document_id INTEGER NOT NULL REFERENCES document(id) ON DELETE CASCADE,
  PRIMARY KEY(opportunity_id,document_id)
);
CREATE TABLE IF NOT EXISTS search(
  id INTEGER PRIMARY KEY, name TEXT NOT NULL, note TEXT NOT NULL, filters TEXT NOT NULL,
  created_at INTEGER NOT NULL, archived INTEGER NOT NULL DEFAULT 0, last_run INTEGER, seen TEXT
);
CREATE TABLE IF NOT EXISTS search_history(
  id INTEGER PRIMARY KEY, at INTEGER NOT NULL, filters TEXT NOT NULL, found INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS journal(
  seq INTEGER PRIMARY KEY, at INTEGER NOT NULL, action TEXT NOT NULL, detail TEXT NOT NULL,
  prev TEXT NOT NULL, hash TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS setting(
  key TEXT PRIMARY KEY, value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS consent(
  id INTEGER PRIMARY KEY, recipient TEXT NOT NULL, purpose TEXT NOT NULL,
  granted_at INTEGER NOT NULL, revoked_at INTEGER
);
CREATE TABLE IF NOT EXISTS gift(
  id TEXT PRIMARY KEY, amount INTEGER NOT NULL, country TEXT NOT NULL, state TEXT NOT NULL,
  created_at INTEGER NOT NULL, receipt TEXT, signature TEXT
);
CREATE TABLE IF NOT EXISTS http_cache(
  source TEXT NOT NULL, url TEXT NOT NULL, etag TEXT, modified TEXT, body TEXT NOT NULL,
  PRIMARY KEY(source,url)
);
