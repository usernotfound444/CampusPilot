# Windows reminders

The user can enable a per-user Windows Task Scheduler task in Reminders. The task invokes the installed executable with `--reminder-worker` every minute in the signed-in user’s interactive session. It can deliver while the main window is closed. Disabling the task stops background delivery and scheduled backups.

The worker resolves times using the profile’s IANA time zone. A daylight-saving gap moves to the next valid minute and an ambiguous time uses the earlier occurrence. Deliveries have stable identities and a short sending lease. Failed native submissions are retried. Older one-time reminders are marked missed after 24 hours. Recurring reminders materialize recent occurrences. Snooze and dismiss are available in delivery history.

Windows notification settings, Focus Assist, a locked session, sleep and power state can affect visibility. The task cannot deliver while the computer is powered off. A successful toast API call confirms submission to Windows, and does not establish that a banner appeared. The task is removed during uninstall.
