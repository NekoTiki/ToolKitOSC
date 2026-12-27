UPDATE `users` SET `last_seen_at` = `last_online_at` WHERE `last_online_at` > `last_seen_at`;
