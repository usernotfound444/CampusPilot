CREATE VIRTUAL TABLE IF NOT EXISTS search_index USING fts5(id UNINDEXED, profile_id UNINDEXED, term_id UNINDEXED, kind UNINDEXED, title, tokenize='unicode61');
INSERT INTO search_index(id,profile_id,term_id,kind,title) SELECT id,profile_id,coalesce(term_id,''),kind,title FROM records;
INSERT INTO search_index(id,profile_id,term_id,kind,title) SELECT s.id,t.profile_id,t.id,'subject',s.name || ' ' || s.code FROM subjects s JOIN terms t ON t.id=s.term_id;
CREATE TRIGGER IF NOT EXISTS records_search_insert AFTER INSERT ON records BEGIN
 INSERT INTO search_index(id,profile_id,term_id,kind,title) VALUES(new.id,new.profile_id,coalesce(new.term_id,''),new.kind,new.title);
END;
CREATE TRIGGER IF NOT EXISTS records_search_update AFTER UPDATE OF title,profile_id,term_id,kind ON records BEGIN
 DELETE FROM search_index WHERE id=old.id;
 INSERT INTO search_index(id,profile_id,term_id,kind,title) VALUES(new.id,new.profile_id,coalesce(new.term_id,''),new.kind,new.title);
END;
CREATE TRIGGER IF NOT EXISTS records_search_delete AFTER DELETE ON records BEGIN DELETE FROM search_index WHERE id=old.id; END;
CREATE TRIGGER IF NOT EXISTS subjects_search_insert AFTER INSERT ON subjects BEGIN
 INSERT INTO search_index(id,profile_id,term_id,kind,title) SELECT new.id,profile_id,new.term_id,'subject',new.name || ' ' || new.code FROM terms WHERE id=new.term_id;
END;
CREATE TRIGGER IF NOT EXISTS subjects_search_update AFTER UPDATE ON subjects BEGIN
 DELETE FROM search_index WHERE id=old.id;
 INSERT INTO search_index(id,profile_id,term_id,kind,title) SELECT new.id,profile_id,new.term_id,'subject',new.name || ' ' || new.code FROM terms WHERE id=new.term_id;
END;
CREATE TRIGGER IF NOT EXISTS subjects_search_delete AFTER DELETE ON subjects BEGIN DELETE FROM search_index WHERE id=old.id; END;
INSERT OR IGNORE INTO migrations(version) VALUES(3);
