ALTER TABLE `rooms` ADD `updated_ms` integer DEFAULT 0 NOT NULL;--> statement-breakpoint
CREATE INDEX `room_age` ON `rooms` (`updated_ms`);--> statement-breakpoint
CREATE INDEX `full_receipts` ON `commands` (`room_id`,`version`) WHERE "commands"."response" NOT IN ('null','0');--> statement-breakpoint
CREATE INDEX `entry_room` ON `entry_receipts` (`room_id`);--> statement-breakpoint
CREATE INDEX `ticket_room` ON `match_tickets` (`room_id`);--> statement-breakpoint
CREATE TRIGGER delete_room BEFORE DELETE ON rooms BEGIN
  DELETE FROM commands WHERE room_id=OLD.id;
  DELETE FROM journal WHERE room_id=OLD.id;
  DELETE FROM seats WHERE room_id=OLD.id;
  DELETE FROM entry_receipts WHERE room_id=OLD.id;
  DELETE FROM match_tickets WHERE room_id=OLD.id;
END;
--> statement-breakpoint
CREATE TRIGGER retire_receipts AFTER UPDATE OF version ON rooms WHEN NEW.version > 50 BEGIN
  UPDATE commands SET response='0' WHERE room_id=NEW.id AND version<=NEW.version-50 AND response NOT IN ('null','0');
END;
