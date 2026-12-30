CREATE TABLE `vrchat_accounts` (
	`discord_id` text PRIMARY KEY NOT NULL,
	`vrchat_id` text NOT NULL,
	`display_name` text NOT NULL,
	`linked_at` integer NOT NULL,
	`verified_at` integer,
	`code` text,
	`code_expires_at` integer,
	FOREIGN KEY (`discord_id`) REFERENCES `users`(`discord_id`) ON UPDATE no action ON DELETE no action
);
--> statement-breakpoint
CREATE UNIQUE INDEX `vrchat_accounts_one_verified_owner` ON `vrchat_accounts` (`vrchat_id`) WHERE "vrchat_accounts"."verified_at" is not null;