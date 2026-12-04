CREATE TABLE `match_tickets` (
	`ticket_hash` text PRIMARY KEY NOT NULL,
	`token_hash` text NOT NULL,
	`mode` text NOT NULL,
	`entrant` text NOT NULL,
	`allow_bots` integer NOT NULL,
	`bot_after_seconds` integer NOT NULL,
	`created_ms` integer NOT NULL,
	`room_id` text,
	`seat` integer,
	FOREIGN KEY (`room_id`) REFERENCES `rooms`(`id`) ON UPDATE no action ON DELETE no action
);
--> statement-breakpoint
CREATE INDEX `match_queue` ON `match_tickets` (`mode`,`room_id`);