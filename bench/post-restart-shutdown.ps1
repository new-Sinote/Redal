# One-shot: runs at boot after the finish-the-app restart (scheduled task
# RedalPostRestartShutdown, SYSTEM, onstart). Deletes itself, then shuts down.
schtasks /delete /tn RedalPostRestartShutdown /f | Out-Null
shutdown /s /t 0
