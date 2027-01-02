-- The per-user TrailBase session store is gone (task origa#3581 round 2):
-- the backend acts through its own service session now and never stores a
-- user's TrailBase pair. The table still holds encrypted tokens from the
-- old backend-login era; dropping it removes the last copy. Rollback to a
-- pre-service-session image after this migration needs the table back
-- (users re-bridge through the application login to repopulate it under
-- the old scheme) — named in the task report.
DROP TABLE IF EXISTS trailbase_user;
