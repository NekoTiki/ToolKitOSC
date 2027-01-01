UPDATE `users` SET `client_seen_at` = `last_online_at` WHERE `last_online_at` > coalesce(`client_seen_at`, 0);
