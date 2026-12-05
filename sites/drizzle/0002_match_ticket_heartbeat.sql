ALTER TABLE `match_tickets` ADD `seen_ms` integer DEFAULT 0 NOT NULL;
--> statement-breakpoint
UPDATE `match_tickets` SET `seen_ms` = `created_ms`;
--> statement-breakpoint
CREATE INDEX `match_expiry` ON `match_tickets` (`seen_ms`) WHERE "match_tickets"."room_id" IS NULL;
